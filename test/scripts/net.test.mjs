// Nothing waits for ever: a server that takes the call and never answers is an error with its reason.
import assert from 'node:assert/strict';
import net from 'node:net';
import test from 'node:test';
import { ask, git } from '../../scripts/penpot/net.mjs';

const mute = net.createServer(() => {});
await new Promise(ready => mute.listen(0, '127.0.0.1', ready));
const url = `http://127.0.0.1:${mute.address().port}/thing`;
test.after(() => mute.close());

test('a request', { timeout: 20_000 }, () => assert.rejects(ask(url, { limit: 200 }), /did not answer in 0\.2 s/));
test('a call of git', { timeout: 20_000 }, () => assert.throws(() => git(['ls-remote', url], { limit: 1500 }), /git ls-remote did not end in 1\.5 s/));
