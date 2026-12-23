# Benchmark instances

`node benches/bench.mjs fetch` fills this folder. The files are not committed.

They come from the [sparrow](https://github.com/JeroenGar/sparrow) repository at commit `07f8bf53dc4d517f2b7c18a07047365e80a2c0d9`, which is published under the MIT licence. Most of them are classic instances from the literature on irregular strip packing, for example `shirts`, `trousers`, `swim` and `marques`. `benches/instances.json` holds their SHA-256 checksums, and the script refuses a file that differs.
