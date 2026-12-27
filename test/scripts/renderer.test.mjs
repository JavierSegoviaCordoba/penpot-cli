import assert from 'node:assert/strict';
import test from 'node:test';
import { functions, newImage } from '../../scripts/changes/renderer.mjs';
import { server } from '../../scripts/changes/server.mjs';
import { image } from '../../scripts/penpot/pins.mjs';
import { layerWith } from '../../scripts/penpot/registry.mjs';
import { short, version } from './invented.mjs';

const rust = (...all) => version({ 'render-wasm/src/wasm/a.rs': all.map(([head, body]) => `#[no_mangle]\npub extern "C" fn ${head} {\n    ${body}\n}\n`).join('\n') });

test('the functions of the renderer that are called here', () => {
  const before = rust(['same()', 'one();'], ['body()', 'if x { one(); }'], ['head(a: u32)', 'one();'], ['away()', 'one();'], ['other()', 'one();']);
  const after = rust(['same()', '// why\n    one();'], ['body()', 'if x { two(); }'], ['head(a: u32, b: u32)', 'one();'], ['other()', 'two();']);
  const found = functions(before, after, [['src/a.cljs', '(h/call m "_same") "_body" "_head" "_away" "_never" "_many_"']]);
  assert.deepEqual(short(found), [['changed', '_body'], ['changed', '_head'], ['gone', '_away'], ['unknown', '_never']]);
  assert.equal(found[0].note, undefined);
  assert.match(found[1].note, /b: u32/);
});

test('the layer of an image is the one that copies the folder', () => {
  const manifest = { layers: [{ digest: 'sha256:a' }, { digest: 'sha256:b' }, { digest: 'sha256:c' }] };
  const history = ['ADD root', 'RUN useradd -d /opt/thing', 'COPY --chown=x:x ./bundle/ /opt/thing/ # buildkit'].map(created_by => ({ created_by }));
  const config = { history: [history[0], { created_by: 'ENV A=1', empty_layer: true }, history[1], history[2]] };
  assert.equal(layerWith('/opt/thing', manifest, config), 'sha256:c');
  assert.equal(layerWith('/opt/none', manifest, config), undefined);
});

test('the image of the new version: its layer, or why there is none', async () => {
  assert.deepEqual(short(await newImage('9.9.9', async () => ({ layer: 'sha256:new' }))), [['changed', `${image.repository}:9.9.9`, 'sha256:new']]);
  assert.deepEqual(await newImage('9.9.9', async () => ({ layer: image.layer })), []);
  const [none] = await newImage('9.9.9', async () => ({ why: 'not yet' }));
  assert.deepEqual([none.kind, none.note], ['missing', 'not yet']);
});

test('the commands of the server, with what they take', () => {
  const file = 'backend/src/app/rpc/commands/things.clj', text = (field, body) => `(def ^:private\n  schema:get-thing\n  [:map ${field}])\n(sv/defmethod ::get-thing {::sm/params schema:get-thing} [cfg] ${body})\n(sv/defmethod ::other {} [] ${body})`;
  const found = server(version({ [file]: text('[:id :int]', '1') }), version({ [file]: text('[:id :uuid]', '1') }), [['src/a.cljs', '(server/rpc "get-thing" {})'], ['cli/b.mjs', "command(url, 'gone-thing', {})"]]);
  assert.deepEqual(short(found), [['changed', 'schema:get-thing'], ['unknown', '::gone-thing']]);
});
