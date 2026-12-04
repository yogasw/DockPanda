/** Authenticated client for DockPanda's local loopback API. Keep the token in trusted local code. */
export class DockPandaClient {
  constructor({ baseUrl = "http://127.0.0.1:19340/v1", token, fetch: fetchImpl = globalThis.fetch }) {
    if (!token || typeof token !== "string") throw new TypeError("A local API token is required");
    this.baseUrl = baseUrl.replace(/\/$/, "");
    this.token = token;
    this.fetch = fetchImpl;
  }

  open(request) { return this.#request("/windows", { method: "POST", body: request }); }
  listProfiles() { return this.#request("/profiles"); }
  createProfile(name) { return this.#request("/profiles", { method: "POST", body: { name } }); }

  async #request(path, { method = "GET", body } = {}) {
    const response = await this.fetch(`${this.baseUrl}${path}`, {
      method,
      headers: { Authorization: `Bearer ${this.token}`, ...(body ? { "Content-Type": "application/json" } : {}) },
      ...(body ? { body: JSON.stringify(body) } : {}),
    });
    const payload = response.status === 204 ? undefined : await response.json();
    if (!response.ok) {
      const error = new Error(payload?.error?.message ?? `DockPanda API returned ${response.status}`);
      error.code = payload?.error?.code ?? "request_failed";
      error.status = response.status;
      throw error;
    }
    return payload;
  }
}
