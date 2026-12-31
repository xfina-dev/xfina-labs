// A whole comparison inside a link, as slidetake.com shares a deck: the JSON is compressed (deflate-raw) and
// base64url-encoded into the hash. A browser never sends the hash, so it reaches no server and needs no storage.
//
//   https://labs.xfina.dev/funding-engine/#deflate:<data>
import { fromJson, toJson } from './comparison.js';

const PREFIX = '#deflate:';

function toBase64Url(bytes) {
  let bin = '';
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}
function fromBase64Url(s) {
  return Uint8Array.from(atob(s.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0));
}
async function pipe(bytes, stream) {
  return new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());
}

export async function toHash(comparison) {
  return PREFIX + toBase64Url(await pipe(new TextEncoder().encode(toJson(comparison)), new CompressionStream('deflate-raw')));
}

export const isShared = (hash) => hash.startsWith(PREFIX);

// Throws, saying why in words that follow "This link can't be opened:".
export async function fromHash(hash) {
  let text;
  try {
    text = new TextDecoder().decode(await pipe(fromBase64Url(hash.slice(PREFIX.length)), new DecompressionStream('deflate-raw')));
  } catch {
    throw new Error('it is damaged or incomplete');
  }
  return fromJson(text);
}
