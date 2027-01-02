// The files of the fonts that the texts are measured with. They stay with the copies of the files, each one with its address as its name, and come only once.
import fs from 'node:fs';
import path from 'node:path';

const google = 'https://fonts.gstatic.com/s';
/** Where a font is in the server, as `penpot-update` says it. */
const places = { penpot: address => `/fonts/${address}`, google: address => address.replace(google, '/internal/gfonts/font'), team: address => `/assets/by-id/${address}` };

/** The address of a font that a token gives to a text that did not have it, from the reason of `penpot-update`; nothing when it is another reason. */
export function missing(why) {
  const address = /there is no file for the font (\S+)/.exec(why)?.[1];
  if (!address) return undefined;
  return { of: address.startsWith(google) ? 'google' : address.includes('.') ? 'penpot' : 'team', address };
}

/** The fonts of the team, as `penpot-update` takes them. */
export const ofTeam = variants => variants.filter(x => x.ttfFileId)
  .map(x => ({ fontId: x.fontId, fontFamily: x.fontFamily, fontWeight: x.fontWeight, fontStyle: x.fontStyle ?? 'normal', ttfFileId: x.ttfFileId }));

/** Brings the ones that are not there. Says how many came. */
export async function bring(fonts, folder, asset) {
  fs.mkdirSync(folder, { recursive: true });
  const came = await Promise.all(fonts.map(async ({ of, address }) => {
    const from = places[of](address), file = path.join(folder, from.replaceAll('/', '_'));
    if (fs.existsSync(file)) return false;
    const fresh = `${file}.${process.pid}.new`;
    fs.writeFileSync(fresh, await asset(from));
    fs.renameSync(fresh, file);
    return true;
  }));
  return came.filter(Boolean).length;
}
