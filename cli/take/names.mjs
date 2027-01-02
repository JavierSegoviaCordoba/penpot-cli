// The files by their name, from the list of the server, in the form that `names` asks the program for it.

/** "File", "Project/File", "Team/Project/File" or an id. */
export const filesNamed = server => async ({ name }) => ({
  files: (await server.files()).filter(x => [x.id, x.name, `${x.project}/${x.name}`, `${x.team}/${x.project}/${x.name}`].includes(name)),
});
