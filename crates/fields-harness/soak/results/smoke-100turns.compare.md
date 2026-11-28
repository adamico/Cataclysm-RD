seeds: 10 per side (1,13,2,21,3,34,5,55,8,89); comparisons: 60; family alpha 0.05 (Holm)
detection target: a mean shift of 1.25 pooled SD per test (alpha 0.05), 1.87 SD after Holm's first step (alpha 0.00083), 80% power

| turn | type         | metric         | BN mean | Rust mean | pooled SD | detectable (Holm) | p      | verdict      |
| ---- | ------------ | -------------- | ------- | --------- | --------- | ----------------- | ------ | ------------ |
| 25   | fd_blood     | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_blood     | sum_intensity  | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_blood     | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_blood     | mean_age       | 26.00   | 26.00     | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_fire      | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_fire      | sum_intensity  | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_fire      | mean_intensity | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_fire      | mean_age       | 26.00   | 26.00     | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_smoke     | tiles          | 5.50    | 5.00      | 0.96      | 1.79              | 0.3620 | same         |
| 25   | fd_smoke     | sum_intensity  | 6.00    | 6.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_smoke     | mean_intensity | 1.12    | 1.26      | 0.27      | 0.51              | 0.3334 | same         |
| 25   | fd_smoke     | mean_age       | 21.45   | 19.40     | 2.32      | 4.34              | 0.0644 | same         |
| 25   | fd_tear_gas  | tiles          | 2.00    | 1.90      | 0.22      | 0.42              | 1.0000 | same         |
| 25   | fd_tear_gas  | sum_intensity  | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_tear_gas  | mean_intensity | 1.00    | 1.10      | 0.22      | 0.42              | 1.0000 | same         |
| 25   | fd_tear_gas  | mean_age       | 22.55   | 21.80     | 2.99      | 5.60              | 0.6089 | same         |
| 25   | fd_toxic_gas | tiles          | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_toxic_gas | sum_intensity  | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_toxic_gas | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 25   | fd_toxic_gas | mean_age       | 143.47  | 141.93    | 3.05      | 5.71              | 0.3165 | same         |
| 50   | fd_blood     | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_blood     | sum_intensity  | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_blood     | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_blood     | mean_age       | 51.00   | 51.00     | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_fire      | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_fire      | sum_intensity  | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_fire      | mean_intensity | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_fire      | mean_age       | 51.00   | 51.00     | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_smoke     | tiles          | 5.80    | 5.70      | 0.56      | 1.05              | 1.0000 | same         |
| 50   | fd_smoke     | sum_intensity  | 6.00    | 6.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_smoke     | mean_intensity | 1.05    | 1.06      | 0.13      | 0.25              | 1.0000 | same         |
| 50   | fd_smoke     | mean_age       | 44.44   | 40.97     | 4.21      | 7.88              | 0.0833 | same         |
| 50   | fd_tear_gas  | tiles          | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_tear_gas  | sum_intensity  | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_tear_gas  | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_tear_gas  | mean_age       | 47.55   | 44.85     | 4.34      | 8.13              | 0.1971 | same         |
| 50   | fd_toxic_gas | tiles          | 2.90    | 3.00      | 0.22      | 0.42              | 1.0000 | same         |
| 50   | fd_toxic_gas | sum_intensity  | 2.90    | 3.00      | 0.22      | 0.42              | 1.0000 | same         |
| 50   | fd_toxic_gas | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 50   | fd_toxic_gas | mean_age       | 160.92  | 166.93    | 17.27     | 32.31             | 0.8522 | same         |
| 100  | fd_blood     | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_blood     | sum_intensity  | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_blood     | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_blood     | mean_age       | 101.00  | 101.00    | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_fire      | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_fire      | sum_intensity  | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_fire      | mean_intensity | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_fire      | mean_age       | 101.00  | 101.00    | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_smoke     | tiles          | 0.50    | 1.10      | 1.04      | 1.94              | 0.2973 | same         |
| 100  | fd_smoke     | sum_intensity  | 0.50    | 1.10      | 1.04      | 1.94              | 0.2973 | same         |
| 100  | fd_smoke     | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same (n 3/6) |
| 100  | fd_smoke     | mean_age       | 66.22   | 78.83     | 18.86     | 35.28             | 0.4144 | same (n 3/6) |
| 100  | fd_tear_gas  | tiles          | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_tear_gas  | sum_intensity  | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_tear_gas  | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_tear_gas  | mean_age       | 97.55   | 94.85     | 4.34      | 8.13              | 0.1971 | same         |
| 100  | fd_toxic_gas | tiles          | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_toxic_gas | sum_intensity  | 2.00    | 2.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_toxic_gas | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same         |
| 100  | fd_toxic_gas | mean_age       | 142.95  | 141.70    | 3.01      | 5.64              | 0.4444 | same         |

0 of 60 comparisons differ after Holm correction.
