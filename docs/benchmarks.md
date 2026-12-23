# Benchmarks

## Against sparrow

[sparrow](https://github.com/JeroenGar/sparrow) is an open-source program for the same kind of problem without the rules of the cloth. PASTAL uses the same collision engine, `jagua-rs`, and its search follows the published method behind sparrow: overlaps are allowed, measured with circles, and removed by a guided local search. The code is our own.

- Computer: AMD Ryzen 5 7600, 6 cores, 12 threads, 31 GB, Windows 11
- 10 seconds per run, seeds 1 to 5, one program at a time
- sparrow 0.3.0 at commit `07f8bf53dc4d517f2b7c18a07047365e80a2c0d9`, release build, default settings; it uses three threads
- The table shows the median length of the strip. Shorter is better, so a negative difference is in favour of PASTAL.
- Every PASTAL result passed the validator with a tolerance of 0.1 mm on a strip that is 1,000 mm wide.

| Instance | sparrow | PASTAL, 3 threads | difference | PASTAL, 12 threads | difference |
|---|---:|---:|---:|---:|---:|
| albano | 10051.95 | 9979.37 | -0.72 % | 9944.08 | -1.07 % |
| dagli | 59.98 | 59.16 | -1.37 % | 58.76 | -2.04 % |
| fu | 31.93 | 31.29 | -1.99 % | 31.37 | -1.74 % |
| jakobs1 | 11.01 | 11.00 | -0.06 % | 11.00 | -0.06 % |
| jakobs2 | 24.00 | 23.99 | -0.04 % | 23.63 | -1.55 % |
| mao | 1762.11 | 1750.52 | -0.66 % | 1749.34 | -0.72 % |
| marques | 78.03 | 77.69 | -0.43 % | 77.59 | -0.56 % |
| shapes0 | 60.56 | 60.00 | -0.92 % | 59.99 | -0.94 % |
| shapes1 | 55.07 | 54.00 | -1.93 % | 54.49 | -1.05 % |
| shirts | 62.17 | 62.25 | +0.13 % | 61.71 | -0.74 % |
| swim | 5990.42 | 6015.26 | +0.41 % | 5939.53 | -0.85 % |
| trousers | 241.71 | 245.32 | +1.50 % | 243.00 | +0.53 % |

**How to read this**

- The target was a median length within 3 % of sparrow at the same time. It is met on all twelve instances. The largest loss is `trousers`.
- The column with three threads is the fair one. With all threads PASTAL uses more processor time than sparrow does.
- With three threads, sparrow is better on `shirts`, `swim` and `trousers`. Those are the instances with the most pieces. Do not read the table as "better than sparrow".
- The settings of the search were chosen with short runs on `marques`, `shirts`, `swim` and `trousers`. These four are therefore not independent. The other eight were not used for that.
- Ten seconds is short. sparrow is made for runs of minutes, and longer runs were not compared.
- Runs with different seeds differ by up to five per cent, so small differences between two medians mean little.

Repeat it with:

```sh
cargo build --release -p pastal-cli
node benches/bench.mjs fetch
node benches/bench.mjs run --sparrow path/to/sparrow
```

## Other targets

Measured on `shirts`, 99 pieces, 12 threads.

| Target | Measured |
|---|---|
| First valid marker in at most 3 s | 0.05 s |
| At most 1 GB of memory | 9 MB at the peak |
| A run stops within 200 ms after it is cancelled | checked by the test `a_running_search_stops_within_200_milliseconds` with 100 pieces |

`cargo bench -p pastal-solver` measures the time for a fixed number of moves.
