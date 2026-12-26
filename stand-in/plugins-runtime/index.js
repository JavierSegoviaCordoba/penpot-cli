// The box where the page runs plugins of other people. Nothing runs in it here: worker.cljs calls the same API without it.
export const initPluginsRuntime = () => { throw new Error('there is no box for plugins here') };
export const getPluginsRuntimeError = () => null;
export const isPluginError = () => false;
