import { readFile } from 'node:fs/promises';

const bytes = await readFile('target/wasm/filter.wasm');
const { instance } = await WebAssembly.instantiate(bytes);
console.log(instance.exports.main(21n));
