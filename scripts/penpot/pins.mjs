// What this program is made with: one version of Penpot, its renderer and the libraries that Penpot takes from git. Nothing else says a version of them but
// package.json and shadow-cljs.edn. `npm run changes` looks for a newer one and says what it changes; it never writes here.
export const penpot = { version: '2.20.2', commit: '4651a5962ffe83925d775d1b80af4e702e9fab81' };

// The renderer is Rust. Building it needs Emscripten and Skia, so it is taken as Penpot publishes it: the layer with the
// exporter of its official image. A layer has the hash of its content as its name, so it cannot change.
export const image = {
  repository: 'penpotapp/exporter',
  folder: '/opt/penpot/exporter',
  layer: 'sha256:b39169bbaf889cb4f3f4ae1c252f3d4f4df16a41e0715f0a05e1532302caf16a',
};

/** The folders of Penpot whose source is compiled. */
export const source = {
  to: 'source',
  url: 'https://github.com/penpot/penpot',
  commit: penpot.commit,
  paths: [
    '/LICENSE',
    '/common/src/',
    '/common/resources/',
    '/exporter/src/app/wasm.cljs',
    '/exporter/src/app/wasm/',
    '/exporter/vendor/',
    '/frontend/src/',
  ],
};

/** The libraries that Penpot takes from git, at the commits that its own deps.edn files have. */
export const libraries = [
  { to: 'datoteka', url: 'https://github.com/funcool/datoteka', commit: '3372f3ab33034030a6118de74592b9fb22d8c7d0', paths: ['/src/', '/LICENSE'] },
  { to: 'tubax', url: 'https://github.com/funcool/tubax', commit: '2d9a986b7f3df27882e2306851df7cd2932ac310', paths: ['/src/', '/LICENSE'] },
  { to: 'potok', url: 'https://github.com/funcool/potok', commit: 'bdebbdb0cace08eea995069d9ab83791465f98b6', paths: ['/src/', '/LICENSE'] },
  { to: 'beicon', url: 'https://github.com/funcool/beicon', commit: 'df7058a2c9531b605a673085967874169f018602', paths: ['/src/', '/LICENSE'] },
  { to: 'rumext', url: 'https://github.com/funcool/rumext', commit: 'd726717721c09d62a9da60f864cab596549bd848', paths: ['/src/', '/LICENSE'] },
  { to: 'tokenscript', url: 'https://github.com/penpot/tokenscript-interpreter', commit: '20db9b16de4562959dc9bdffbb723ec667c86e8c', paths: ['/src/', '/resources/', '/LICENSE'] },
  { to: 'garden', url: 'https://github.com/noprompt/garden', commit: '05590ecb5f6fa670856f3d1ab400aa4961047480', paths: ['/src/', '/README.md'] },
];
