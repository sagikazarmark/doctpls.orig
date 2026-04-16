# Performance notes

## 2026-03-09 - Stream unchanged DOCX ZIP entries

- Tried replacing the temporary `Vec` copy for unchanged DOCX ZIP members with `io::copy` while rewriting the archive.
- Target benchmark: `docx_render/benchmark_archive_10mb`.
- Before: time `[4.9512 ms 5.0764 ms 5.2474 ms]`, throughput `[1.8617 GiB/s 1.9244 GiB/s 1.9731 GiB/s]`.
- After: time `[4.1153 ms 4.1514 ms 4.1916 ms]`, throughput `[2.3307 GiB/s 2.3532 GiB/s 2.3738 GiB/s]`.
- Criterion change: time `[-20.053% -18.414% -16.711%]` with `p = 0.00`, throughput `[+20.063% +22.570% +25.084%]`.
- Verdict: improved. The result easily clears the >2% threshold and Criterion reports a statistically significant win.
- Likely reason: streaming unchanged members avoids per-entry allocation and an extra memory copy, which matters when large archives are dominated by pass-through files.
- Benchmark note: only one 10 MB archive benchmark is shown here, so this confirms the intended hot path but does not say much about smaller archives or template-heavy cases. The "before" run was effectively neutral versus its prior baseline, while the "after" run shows a clear separation, so this benchmark does not look especially flaky for this change.

## 2026-03-09 - Preallocate rewritten DOCX buffer

- Tried initializing the rewritten DOCX output `Vec` with the input archive size before copying ZIP members into it.
- Target benchmark: `docx_render/benchmark_archive_10mb`.
- Before: time `[4.4871 ms 4.5893 ms 4.6677 ms]`, throughput `[2.0929 GiB/s 2.1287 GiB/s 2.1771 GiB/s]`.
- After: time `[3.4749 ms 3.4883 ms 3.5006 ms]`, throughput `[2.7907 GiB/s 2.8006 GiB/s 2.8113 GiB/s]`.
- Criterion change: time `[-24.997% -23.606% -22.247%]` with `p = 0.00`, throughput `[+28.613% +30.900% +33.328%]`.
- Verdict: improved. This is a clear win on the targeted archive-heavy benchmark and easily exceeds the >2% threshold.
- Likely reason: reserving roughly the final archive size up front avoids repeated `Vec` growth and memcpy churn while pass-through ZIP payloads are copied into the rewritten DOCX.
- Benchmark note: only the 10 MB archive benchmark is shown here, so this validates the intended large-archive path but does not say whether smaller archives or more template-heavy cases move much. Criterion reports a statistically significant improvement despite 3 mild outliers, so the signal still looks strong rather than flaky.

## 2026-03-09 - No-op iteration follow-up benchmark

- Code changes: none. The optimization pass for this iteration did not land any edits, so there is no new implementation change to attribute performance movement to.
- Target benchmark: `docx_render/benchmark_archive_10mb`.
- Current result: time `[4.0707 ms 4.6703 ms 5.3796 ms]`, throughput `[1.8159 GiB/s 2.0918 GiB/s 2.3999 GiB/s]`.
- Criterion change: time `[+31.282% +43.887% +51.808%]` with `p = 0.00`, throughput `[-34.127% -30.501% -23.828%]`.
- Verdict: regression versus the stored baseline, but because this iteration made no code changes, the result is more likely explained by run-to-run variance, machine load, thermal throttling, IO/cache effects, or comparison against an unusually fast prior baseline rather than a fresh code regression.
- Benchmark note: the confidence interval is much wider than the earlier wins and Criterion reports 2 low severe outliers out of 10 samples, which weakens trust in the exact magnitude even though the regression signal is statistically significant.
- Tuning note: `10` samples looks a bit thin for a benchmark with this much spread. Re-running with a larger sample size and/or longer measurement window would help confirm whether the slowdown reproduces cleanly.
- Future run idea: repeat `benchmark_archive_10mb` several times back-to-back, and if it stays noisy, increase sample size, extend warmup/measurement time, and consider checking smaller archives or more template-heavy cases to see whether the variance is specific to this large pass-through path.

## 2026-03-10 - No-op iteration rerun benchmark

- Code changes: none. The optimization agent again made no edits this iteration, so there is still no implementation change to credit for movement in either direction.
- Apparent reason: this looks like a straight re-measurement of the existing code rather than a newly optimized path landing between runs.
- Target benchmark: `docx_render/benchmark_archive_10mb`.
- Current result: time `[3.2655 ms 3.2778 ms 3.2941 ms]`, throughput `[2.9657 GiB/s 2.9804 GiB/s 2.9916 GiB/s]`.
- Criterion change: time `[-38.253% -34.604% -28.862%]` with `p = 0.00`, throughput `[+40.571% +52.914% +61.951%]`.
- Verdict: strong improvement versus the stored baseline, but because this iteration also made no code changes, this should be treated as benchmark variability or baseline sensitivity rather than evidence of a fresh optimization.
- Benchmark note: this clean win directly contradicts the prior no-op regression entry, which is a useful signal in itself. The large swing across two no-change iterations suggests that one-off comparisons against the stored baseline can overstate both regressions and wins for this benchmark.
- Tuning note: `10` samples is still light for a benchmark that can flip from a large apparent regression to a large apparent improvement with no code changes. A larger sample size and/or longer measurement window would make no-op validation more trustworthy.
- Future run idea: run `benchmark_archive_10mb` several times in the same session, preferably with increased samples and measurement time, then compare the spread across runs. If it remains unstable, add smaller-archive and more template-heavy cases so the large pass-through benchmark is not the only signal.

## 2026-03-10 - No-op large-archive benchmark

- Code changes: none. The optimization agent made no edits this iteration, so there is still no new implementation change to attribute the movement to.
- Apparent reason: this appears to be a benchmark rerun on a different target size rather than a fresh optimization landing; the most likely explanation is baseline sensitivity plus ordinary run-to-run environment effects.
- Target benchmark: `docx_render/benchmark_archive_100mb`.
- Current result: time `[26.944 ms 27.379 ms 27.695 ms]`, throughput `[3.5262 GiB/s 3.5669 GiB/s 3.6245 GiB/s]`.
- Criterion change: time `[-26.090% -25.284% -24.587%]` with `p = 0.00`, throughput `[+32.603% +33.841% +35.300%]`.
- Verdict: strong improvement versus the stored baseline, but with no code changes this should still be treated as a measurement update, not evidence of a new optimization.
- Benchmark note: compared with the recent no-op `10mb` swings, this `100mb` run looks much tighter, which may mean the larger archive better amortizes setup noise and gives a more stable signal for the pass-through-heavy path.
- Tuning note: the default `10` samples were enough to show a clean separation here, but it is still worth increasing sample size or measurement time when validating no-op runs so the comparison does not depend too heavily on a single stored baseline.
- Future run idea: repeat `benchmark_archive_100mb` a few times in the same session and compare its spread against `benchmark_archive_10mb`. If `100mb` stays materially steadier, it may be the better primary benchmark for archive-copy optimizations, with smaller or more template-heavy cases kept as secondary coverage.

## 2026-03-10 - No-op large-archive benchmark rerun

- Code changes: none. The optimization agent again made no edits this iteration, so there is still no implementation change to explain the movement.
- Apparent reason: this looks like another straight rerun of the existing code on `benchmark_archive_100mb`; with no landed code change, the most plausible explanation is baseline sensitivity and ordinary benchmark environment variation rather than a fresh regression.
- Target benchmark: `docx_render/benchmark_archive_100mb`.
- Current result: time `[27.333 ms 27.623 ms 27.962 ms]`, throughput `[3.4926 GiB/s 3.5354 GiB/s 3.5729 GiB/s]`.
- Criterion change: time `[+3.8088% +5.3709% +6.8937%]` with `p = 0.00`, throughput `[-6.4491% -5.0972% -3.6691%]`.
- Verdict: mild regression versus the stored baseline, but because this is another no-op run it should be treated as measurement drift or baseline mismatch rather than evidence of a newly introduced slowdown.
- Benchmark note: this directly follows a no-op `100mb` run that showed a large improvement, so the sign flip on the same benchmark is itself the important observation. Even though the within-run interval is fairly tight, comparisons against the stored baseline can still swing from strong win to modest loss without any code change.
- Tuning note: `10` samples still seems workable for getting a quick directional read on `100mb`, but it is not enough to make no-op baseline comparisons feel robust. Increasing sample count and/or measurement time would help separate real movement from baseline noise.
- Future run idea: run `benchmark_archive_100mb` several times back-to-back in the same session and compare the distribution of medians instead of leaning on a single stored baseline result. If the no-op spread remains a few percent wide, consider refreshing the saved baseline more often and keeping `benchmark_archive_10mb` plus a more template-heavy case as secondary checks.
