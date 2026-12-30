// What every command answers with `--json`: one envelope, with what was asked and how it ended. See docs/json.md, that says each field.
// A field is always there, also when it is empty, and nothing is null: what can be one thing or another has a `type`, and only the fields of that type.

/** It goes up only when a change breaks who reads it: a field that goes away or changes, or a new `type`. */
export const format = 1;

/** `extension`: the name of the one that brings the command. */
export const envelope = ({ name, extension }, outcome) => ({ format, command: extension ? { type: 'extension', name: extension, command: name } : { type: name }, outcome });

export const errorOf = (message, problems = []) => ({ message: String(message), problems });
export const failed = (message, problems) => ({ type: 'failed', error: errorOf(message, problems) });
/** What ends with nothing to give but what a person reads. */
export const done = ({ files = [], versions = [], paths = [], said = [] } = {}) => ({ type: 'done', files, versions, paths, said });
/** `none`: what was not looked at, with its reason. Without it the answer would be taken for the whole one. */
export const complete = (found, none = []) => (none.length ? { type: 'partial', ...found, notLooked: none } : { type: 'complete', ...found });
