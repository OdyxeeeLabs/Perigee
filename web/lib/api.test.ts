import assert from "node:assert/strict";
import {
  validateAnalyzeRequest,
  validateAnalyzeWasmRequest,
  apiClient,
  apiUrl,
  API_URL,
  ApiError,
  API_ERROR_FALLBACK_MESSAGE,
} from "./api";

void (async () => {
  const validRequest = await validateAnalyzeRequest({
    contract_id: "CAEZJVJ4N7P7GRUVD5NG5LYYH23AQHJUKQEUHW54LR5PGQX3V7FXD7Q",
    function_name: "transfer",
    args: ["alice", "bob", "100"],
    protocol_version: 20,
    enable_experimental: true,
  });
  assert.equal(validRequest.function_name, "transfer");
  await assert.rejects(
    () =>
      validateAnalyzeRequest({
        contract_id: "",
        function_name: "",
        protocol_version: 0,
      }),
    /contract_id|function_name|protocol_version/,
  );
  const validWasmRequest = await validateAnalyzeWasmRequest({
    wasm_bytes: "abc123",
    function_name: "mint",
    args: ["1"],
  });
  assert.equal(validWasmRequest.function_name, "mint");
  await assert.rejects(
    () => validateAnalyzeWasmRequest({ wasm_bytes: "", function_name: "" }),
    /wasm_bytes|function_name/,
  );

  // W02: HTTP 204 No Content resolves to null without parsing a JSON body,
  // even when the server still sends a JSON content-type.
  {
    const originalFetch = globalThis.fetch;
    const originalJson = Response.prototype.json;
    const originalText = Response.prototype.text;
    let jsonCalls = 0;
    let textCalls = 0;
    Response.prototype.json = function (this: Response) {
      jsonCalls++;
      return originalJson.call(this);
    };
    Response.prototype.text = function (this: Response) {
      textCalls++;
      return originalText.call(this);
    };

    let fetchCalls = 0;
    globalThis.fetch = (async () => {
      fetchCalls++;
      return new Response(null, {
        status: 204,
        headers: { "content-type": "application/json" },
      });
    }) as typeof fetch;

    try {
      for (const call of [
        () => apiClient.delete("/managers/m-1"),
        () => apiClient.post("/vaults/v-1/archive", { reason: "done" }),
        () => apiClient.get("/health"),
      ]) {
        const result = await call();
        assert.equal(result, null);
      }
      assert.equal(fetchCalls, 3, "a 204 is a success: no retries");
      assert.equal(jsonCalls, 0, "an empty 204 body must not be JSON-parsed");
      assert.equal(textCalls, 0, "an empty 204 body must not be read at all");
    } finally {
      Response.prototype.json = originalJson;
      Response.prototype.text = originalText;
      globalThis.fetch = originalFetch;
    }
  }

  // W04: an Authorization header set by the caller wins over the `token`
  // option (the client only adds a Bearer token when none is present).
  {
    const originalFetch = globalThis.fetch;
    const seen: Array<string | null> = [];
    globalThis.fetch = (async (_url: string | URL | Request, init?: RequestInit) => {
      seen.push(new Headers(init?.headers).get("Authorization"));
      return new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    }) as typeof fetch;

    try {
      // Plain object, Headers instance and lower-case header name all count.
      await apiClient.get("/vaults", {
        token: "token-from-option",
        headers: { Authorization: "Basic caller-credentials" },
      });
      await apiClient.post("/vaults", { name: "v" }, {
        token: "token-from-option",
        headers: new Headers({ Authorization: "Bearer caller-token" }),
      });
      await apiClient.get("/vaults", {
        token: "token-from-option",
        headers: { authorization: "ApiKey lower-case" },
      });
      // Without a caller header, the token option is used.
      await apiClient.get("/vaults", { token: "token-from-option" });

      assert.deepEqual(seen, [
        "Basic caller-credentials",
        "Bearer caller-token",
        "ApiKey lower-case",
        "Bearer token-from-option",
      ]);
    } finally {
      globalThis.fetch = originalFetch;
    }
  }

  // W05: a transient network failure (fetch rejects with TypeError) is
  // retried and the request resolves; the fetch mock is always restored.
  {
    const originalFetch = globalThis.fetch;
    let calls = 0;
    globalThis.fetch = (async () => {
      calls++;
      if (calls === 1) {
        throw new TypeError("fetch failed: ECONNRESET");
      }
      return new Response(JSON.stringify({ ok: true, attempt: calls }), {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    }) as typeof fetch;

    try {
      const result = await apiClient.get<{ ok: boolean; attempt: number }>("/health");
      assert.deepEqual(result, { ok: true, attempt: 2 });
      assert.equal(calls, 2, "one failure, one successful retry");
    } finally {
      globalThis.fetch = originalFetch;
    }
    assert.equal(globalThis.fetch, originalFetch, "mock must not leak into later tests");
  }

  // W06: non-retryable 4xx responses fail once with ApiError, without retries.
  {
    const originalFetch = globalThis.fetch;
    try {
      for (const status of [400, 401, 403, 404, 409, 422]) {
        let calls = 0;
        globalThis.fetch = (async () => {
          calls++;
          return new Response(JSON.stringify({ message: `client error ${status}` }), {
            status,
            headers: { "content-type": "application/json" },
          });
        }) as typeof fetch;

        await assert.rejects(
          () => apiClient.post("/vaults", { name: "v" }),
          (error: unknown) => {
            assert.ok(error instanceof ApiError);
            assert.equal(error.status, status);
            assert.match(error.message, new RegExp(`client error ${status}`));
            return true;
          },
        );
        assert.equal(calls, 1, `HTTP ${status} must not be retried`);
      }
    } finally {
      globalThis.fetch = originalFetch;
    }
  }

  // Retry/backoff: transient failures eventually succeed
  {
    const originalFetch = globalThis.fetch;
    let callCount = 0;

    globalThis.fetch = (async () => {
      callCount++;
      if (callCount < 3) {
        return new Response(JSON.stringify({ message: "Service unavailable" }), {
          status: 503,
          headers: { "content-type": "application/json" },
        });
      }
      return new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    }) as typeof fetch;

    const result = await apiClient.get<{ ok: boolean }>("/health");
    assert.equal(callCount, 3);
    assert.equal(result.ok, true);

    globalThis.fetch = originalFetch;
  }

  // Retry/backoff: gives up after max attempts on persistent failure
  {
    const originalFetch = globalThis.fetch;
    let callCount = 0;

    globalThis.fetch = (async () => {
      callCount++;
      return new Response(JSON.stringify({ message: "Service unavailable" }), {
        status: 503,
        headers: { "content-type": "application/json" },
      });
    }) as typeof fetch;

    await assert.rejects(() => apiClient.get("/health"), ApiError);
    assert.equal(callCount, 4);

    globalThis.fetch = originalFetch;
  }

  // Versioning: request headers include X-API-Version
  {
    const originalFetch = globalThis.fetch;
    let capturedHeader: string | null = null;

    globalThis.fetch = (async (_url: string | URL | Request, init?: RequestInit) => {
      const headers = new Headers(init?.headers);
      capturedHeader = headers.get("X-API-Version");
      return new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    }) as typeof fetch;

    await apiClient.get<{ ok: boolean }>("/health");
    assert.equal(capturedHeader, "v1");

    globalThis.fetch = originalFetch;
  }

  // W01: query parameter values with spaces and reserved characters are
  // encoded, and parameters already in the path are preserved.
  {
    const values = {
      q: "hello world",
      filter: "a&b=c",
      tag: "#latest",
      sum: "1+1",
      pct: "100%",
      path: "/vaults/1?x",
      name: "Zoë Ünïcode",
    };
    const url = apiUrl("/search", values);
    const parsed = new URL(url);

    assert.equal(parsed.origin + parsed.pathname, `${API_URL}/search`);
    // Round-trips exactly: nothing is lost or split into extra parameters.
    for (const [key, value] of Object.entries(values)) {
      assert.equal(parsed.searchParams.get(key), value, key);
    }
    assert.deepEqual([...parsed.searchParams.keys()], Object.keys(values));

    // Reserved characters are percent-encoded in the raw URL.
    const query = url.slice(url.indexOf("?") + 1);
    assert.ok(!query.includes(" "), "no raw spaces");
    assert.match(query, /q=hello(\+|%20)world/);
    assert.match(query, /filter=a%26b%3Dc/);
    assert.match(query, /tag=%23latest/);
    assert.match(query, /sum=1%2B1/);
    assert.match(query, /pct=100%25/);
    assert.ok(!url.includes("#"), "a # in a value must not start a fragment");

    // Existing parameters in the path survive; new ones are appended.
    const withExisting = new URL(apiUrl("/vaults?sort=desc&page=2", { manager_id: "m 1" }));
    assert.equal(withExisting.searchParams.get("sort"), "desc");
    assert.equal(withExisting.searchParams.get("page"), "2");
    assert.equal(withExisting.searchParams.get("manager_id"), "m 1");

    // A param with the same name as an existing one replaces it (no duplicates).
    const replaced = new URL(apiUrl("/vaults?page=2", { page: 3 }));
    assert.deepEqual(replaced.searchParams.getAll("page"), ["3"]);

    // null/undefined are skipped; numbers and booleans are stringified.
    const mixed = new URL(apiUrl("vaults", { a: null, b: undefined, c: 0, d: false }));
    assert.equal(mixed.pathname.endsWith("/vaults"), true);
    assert.equal(mixed.searchParams.has("a"), false);
    assert.equal(mixed.searchParams.has("b"), false);
    assert.equal(mixed.searchParams.get("c"), "0");
    assert.equal(mixed.searchParams.get("d"), "false");

    // The encoded params reach fetch unchanged.
    const originalFetch = globalThis.fetch;
    let requested = "";
    globalThis.fetch = (async (input: string | URL | Request) => {
      requested = String(input);
      return new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    }) as typeof fetch;
    await apiClient.get("/search", { params: { q: "a b&c" } });
    assert.equal(new URL(requested).searchParams.get("q"), "a b&c");
    globalThis.fetch = originalFetch;
  }

  // W03: a non-JSON error response without a `message` keeps its status
  // details and gets a safe message (the raw body is never echoed).
  {
    const originalFetch = globalThis.fetch;
    const html = "<html><body><h1>Internal details: stack at db.rs:42</h1></body></html>";

    globalThis.fetch = (async () =>
      new Response(html, {
        status: 404,
        statusText: "Not Found",
        headers: { "content-type": "text/html" },
      })) as typeof fetch;

    await assert.rejects(
      () => apiClient.get("/missing"),
      (error: unknown) => {
        assert.ok(error instanceof ApiError);
        assert.equal(error.name, "ApiError");
        assert.equal(error.status, 404);
        assert.equal(error.statusText, "Not Found");
        assert.equal(error.body, html);
        assert.equal(error.message, "API Error 404: Not Found");
        assert.ok(!error.message.includes("db.rs"), "body must not leak into the message");
        return true;
      },
    );

    // HTTP/2 responses have no status text: use the fixed fallback.
    globalThis.fetch = (async () =>
      new Response("upstream exploded", {
        status: 400,
        statusText: "",
        headers: { "content-type": "text/plain" },
      })) as typeof fetch;

    await assert.rejects(
      () => apiClient.get("/bad"),
      (error: unknown) => {
        assert.ok(error instanceof ApiError);
        assert.equal(error.status, 400);
        assert.equal(error.statusText, "");
        assert.equal(error.body, "upstream exploded");
        assert.equal(error.message, `API Error 400: ${API_ERROR_FALLBACK_MESSAGE}`);
        return true;
      },
    );

    globalThis.fetch = originalFetch;

    // JSON body without `message`, or with a blank one, also falls back.
    assert.equal(
      new ApiError(409, "Conflict", { error: "version_mismatch" }).message,
      "API Error 409: Conflict",
    );
    assert.equal(
      new ApiError(422, "", { message: "   " }).message,
      `API Error 422: ${API_ERROR_FALLBACK_MESSAGE}`,
    );
    // A real message still wins.
    assert.equal(
      new ApiError(400, "Bad Request", { message: "name is required" }).message,
      "API Error 400: name is required",
    );
  }

  // W07: FormData bodies are passed through untouched: not JSON-stringified
  // and no forced JSON Content-Type (fetch sets the multipart boundary).
  {
    const originalFetch = globalThis.fetch;
    const seen: Array<{ body: unknown; contentType: string | null; accept: string | null }> = [];
    globalThis.fetch = (async (_url: string | URL | Request, init?: RequestInit) => {
      const headers = new Headers(init?.headers);
      seen.push({ body: init?.body, contentType: headers.get("Content-Type"), accept: headers.get("Accept") });
      return new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { "content-type": "application/json" },
      });
    }) as typeof fetch;

    try {
      const form = new FormData();
      form.append("name", "vault report");
      form.append("file", new Blob(["wasm"], { type: "application/wasm" }), "contract.wasm");

      await apiClient.post("/uploads", form);
      await apiClient.put("/uploads/1", form);

      for (const call of seen) {
        assert.equal(call.body, form, "the same FormData instance reaches fetch");
        assert.ok(call.body instanceof FormData, "not JSON-stringified");
        assert.equal(call.contentType, null, "no forced JSON content type");
        assert.equal(call.accept, "application/json");
      }
      assert.equal(seen.length, 2);

      // A plain object, by contrast, is stringified with a JSON content type.
      await apiClient.post("/vaults", { name: "v" });
      assert.equal(seen[2].body, JSON.stringify({ name: "v" }));
      assert.equal(seen[2].contentType, "application/json");
    } finally {
      globalThis.fetch = originalFetch;
    }
  }
})();
