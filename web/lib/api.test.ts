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

