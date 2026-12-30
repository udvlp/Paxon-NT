// Compiles the program of the page with V8's optimizing compiler, every function at once:
//
//   node --no-liftoff --no-wasm-lazy-compilation packaging/web/check.js out/web/v<N>/paxon_web_bg.wasm
//
// Some versions of V8 (seen in 13.6 and 14.1: Chrome 136 and 141, Node 24 and 25; no more in
// 14.6) divide by zero while they unroll certain loops, and the tab or Node is gone without a
// word. CI runs this with such a Node: a new build must not bring a loop of that kind.
const { readFileSync } = require('node:fs');

const begun = Date.now();
new WebAssembly.Module(readFileSync(process.argv[2]));
console.log(`compiled by V8 ${process.versions.v8} in ${Date.now() - begun} ms`);
