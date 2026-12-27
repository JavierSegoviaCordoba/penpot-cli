// Reads a public image of Docker Hub without Docker.
import { createHash } from 'node:crypto';
import { gunzipSync } from 'node:zlib';
import { ask } from './net.mjs';

const kinds = ['application/vnd.oci.image.index.v1+json', 'application/vnd.oci.image.manifest.v1+json', 'application/vnd.docker.distribution.manifest.list.v2+json', 'application/vnd.docker.distribution.manifest.v2+json'];
const json = bytes => JSON.parse(bytes.toString('utf8'));

async function reader(repository) {
  const { ok, status, bytes } = await ask(`https://auth.docker.io/token?service=registry.docker.io&scope=repository:${repository}:pull`);
  if (!ok) throw new Error(`Docker Hub does not let ${repository} be read: ${status}`);
  const headers = { authorization: `Bearer ${json(bytes).token}` };
  return (what, more) => ask(`https://registry-1.docker.io/v2/${repository}/${what}`, { headers: { ...headers, accept: kinds.join(', ') }, ...more });
}

/** The files of a tar, by name, only the ones of `wanted`. */
function untar(tar, wanted) {
  const out = {}, text = (from, to) => tar.toString('utf8', from, to).replace(/\0.*$/s, '');
  for (let i = 0; i < tar.length && tar[i];) {
    const name = text(i, i + 100), prefix = text(i + 345, i + 500);
    const size = parseInt(tar.toString('utf8', i + 124, i + 136), 8), whole = prefix ? `${prefix}/${name}` : name;
    if (wanted.includes(whole)) out[whole] = tar.subarray(i + 512, i + 512 + size);
    i += 512 + Math.ceil(size / 512) * 512;
  }
  return out;
}

/** The files `wanted` of a layer, by name. A layer is a tar, compressed. */
export async function filesOf({ repository, layer }, wanted) {
  const { ok, status, bytes } = await (await reader(repository))(`blobs/${layer}`, { limit: 300_000 });
  if (!ok) throw new Error(`the layer with the renderer cannot be read: ${status}`);
  const hash = 'sha256:' + createHash('sha256').update(bytes).digest('hex');
  if (hash !== layer) throw new Error(`the layer with the renderer is another one: ${hash}`);
  const out = untar(gunzipSync(bytes), wanted);
  for (const name of wanted) if (!out[name]) throw new Error(`the layer with the renderer does not have ${name}`);
  return out;
}

/** The layer of an image that copies something into `folder`. The history of the image has one row for each layer and more, that are `empty_layer`. */
export function layerWith(folder, manifest, config) {
  const rows = config.history.filter(row => !row.empty_layer), at = rows.findIndex(({ created_by: by = '' }) => by.startsWith('COPY') && by.replace(/ # buildkit$/, '').replace(/\/$/, '').endsWith(` ${folder}`));
  return manifest.layers[at]?.digest;
}

/** The layer with `folder` of the image of a version: { layer }, or { why } when there is none to take. */
export async function published(repository, version, folder) {
  const read = await reader(repository), get = async what => {
    const { ok, status, bytes } = await read(what);
    if (!ok && status !== 404) throw new Error(`Docker Hub does not give ${repository} ${what}: ${status}`);
    return ok ? json(bytes) : null;
  };
  const index = await get(`manifests/${version}`);
  if (!index) return { why: 'it is not published, and without it there is no renderer of that version' };
  const one = index.manifests?.find(({ platform }) => platform?.architecture === 'amd64'), manifest = one ? await get(`manifests/${one.digest}`) : index;
  const layer = layerWith(folder, manifest, await get(`blobs/${manifest.config.digest}`));
  return layer ? { layer } : { why: `no layer of it copies ${folder}: the image is made in another way, and scripts/penpot/registry.mjs has to know it` };
}
