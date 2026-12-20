import assert from "node:assert/strict";
import {
  validateAnalyzeRequest,
  validateAnalyzeWasmRequest,
  apiClient,
  ApiError,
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
})();

