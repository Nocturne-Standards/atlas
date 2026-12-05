/**
 * A `read` over a Dusk node's HTTP API, with an injected `fetch`.
 *
 * The path (`/on/contracts:<id>/<fn>`), octet-stream request and raw rkyv
 * reply are tested against Rusk 1.7.3 for `guardian`,
 * `timelock_blocks`, `pending` and `resolve` (unknown name).
 * `resolve` for a name that is set and a pending change are covered by the
 * goldens.
 * The node's `/on/node/info` needs POST, not GET.
 *
 * @module
 */

/**
 * @param {{ node: string, fetch: (url: string, init: object) => Promise<any> }} options
 * @returns {(contractId: string, fnName: string, args: Uint8Array) => Promise<Uint8Array>}
 */
export function nodeRead({ node, fetch }) {
  const base = node.replace(/\/+$/, "");

  return async (contractId, fnName, args) => {
    const response = await fetch(`${base}/on/contracts:${contractId}/${fnName}`, {
      method: "POST",
      headers: { "content-type": "application/octet-stream" },
      body: args,
    });
    if (!response.ok) {
      throw new Error(`Node read ${fnName} failed with HTTP ${response.status}`);
    }
    return new Uint8Array(await response.arrayBuffer());
  };
}
