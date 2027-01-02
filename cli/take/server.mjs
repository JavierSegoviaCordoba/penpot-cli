// The few lists that an update needs of the server, and its fonts. The files themselves are for `penpot-save`.
import fs from 'node:fs';
import { Refusal } from '../print.mjs';

const limit = 120_000;

/** Who asks, as the program does: the token or the session of the environment, or the ones of the file of the account. It is read each time, as Penpot renews the session. */
function who(account) {
  const { token, session } = account.file ? JSON.parse(fs.readFileSync(account.file, 'utf8')) : { token: process.env.PENPOT_CLI_TOKEN, session: process.env.PENPOT_CLI_SESSION };
  return token ? { authorization: `Token ${token}` } : { cookie: session };
}

export function server(account, get = fetch) {
  async function ask(path, options, what) {
    let why;
    // A server that is busy or starts again: what is asked here changes nothing, so it can be asked again.
    for (const pause of [0, 1000, 3000]) {
      if (pause) await new Promise(resolve => { setTimeout(resolve, pause); });
      const answer = await get(`${account.url}${path}`, { ...options, headers: { ...who(account), ...options.headers }, signal: AbortSignal.timeout(limit) }).catch(error => { why = error.cause?.code || error.message; });
      if (answer?.ok) return answer;
      if (answer && answer.status < 500 && answer.status !== 429) throw new Refusal(answer.status === 401 ? `${account.url} does not know this account any more: \`penpot-cli login\`` : `the server does not give ${what} (${answer.status})`);
      why = answer ? `${answer.status}` : why;
    }
    throw new Refusal(`the server does not give ${what}: ${why}`);
  }
  const rpc = async (name, body = {}) => (await ask(`/api/rpc/command/${name}`, { method: 'POST', body: JSON.stringify(body), headers: { 'content-type': 'application/json', accept: 'application/json' } }, name)).json();

  /** Every file that is not in the bin, with its project and its team. */
  async function files() {
    const ofTeam = async team => {
      const projects = (await rpc('get-projects', { teamId: team.id })).filter(x => !x.deletedAt);
      const lists = await Promise.all(projects.map(async x => (await rpc('get-project-files', { projectId: x.id })).map(file => ({ ...file, project: x.name, team: team.name, teamId: team.id }))));
      return lists.flat();
    };
    return (await Promise.all((await rpc('get-teams')).map(ofTeam))).flat();
  }
  return {
    files,
    links: id => rpc('get-file-libraries', { fileId: id }),
    /** The ids of the files that use it. */
    users: async id => (await rpc('get-library-file-references', { fileId: id })).map(x => x.id),
    fonts: id => rpc('get-font-variants', { fileId: id }),
    asset: async address => Buffer.from(await (await ask(address, {}, `the font ${address}`)).arrayBuffer()),
  };
}
