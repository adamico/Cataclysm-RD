seeds: 10 per side (1,13,2,21,3,34,5,55,8,89); comparisons: 24; family alpha 0.05 (Holm)
detection target: a mean shift of 1.25 pooled SD per test (alpha 0.05), 1.75 SD after Holm's first step (alpha 0.00208), 80% power

| turn | type     | metric         | BN mean | Rust mean | pooled SD | detectable (Holm) | p      | verdict |
| ---- | -------- | -------------- | ------- | --------- | --------- | ----------------- | ------ | ------- |
| 25   | fd_acid  | tiles          | 31.00   | 31.00     | 0.00      | 0.00              | 1.0000 | same    |
| 25   | fd_acid  | sum_intensity  | 56.10   | 56.20     | 0.90      | 1.57              | 1.0000 | same    |
| 25   | fd_acid  | mean_intensity | 1.81    | 1.81      | 0.03      | 0.05              | 1.0000 | same    |
| 25   | fd_acid  | mean_age       | 38.88   | 39.33     | 2.08      | 3.65              | 0.6256 | same    |
| 25   | fd_blood | tiles          | 19.00   | 19.00     | 0.00      | 0.00              | 1.0000 | same    |
| 25   | fd_blood | sum_intensity  | 21.00   | 21.00     | 0.00      | 0.00              | 1.0000 | same    |
| 25   | fd_blood | mean_intensity | 1.11    | 1.11      | 0.00      | 0.00              | 1.0000 | same    |
| 25   | fd_blood | mean_age       | 323.16  | 323.16    | 0.00      | 0.00              | 1.0000 | same    |
| 50   | fd_acid  | tiles          | 30.50   | 30.30     | 0.69      | 1.21              | 0.7454 | same    |
| 50   | fd_acid  | sum_intensity  | 46.50   | 45.80     | 1.34      | 2.34              | 0.3289 | same    |
| 50   | fd_acid  | mean_intensity | 1.52    | 1.51      | 0.04      | 0.07              | 0.5290 | same    |
| 50   | fd_acid  | mean_age       | 40.40   | 38.94     | 3.12      | 5.48              | 0.3105 | same    |
| 50   | fd_blood | tiles          | 19.00   | 19.00     | 0.00      | 0.00              | 1.0000 | same    |
| 50   | fd_blood | sum_intensity  | 21.00   | 21.00     | 0.00      | 0.00              | 1.0000 | same    |
| 50   | fd_blood | mean_intensity | 1.11    | 1.11      | 0.00      | 0.00              | 1.0000 | same    |
| 50   | fd_blood | mean_age       | 348.16  | 348.16    | 0.00      | 0.00              | 1.0000 | same    |
| 100  | fd_acid  | tiles          | 18.20   | 18.40     | 0.88      | 1.55              | 0.8009 | same    |
| 100  | fd_acid  | sum_intensity  | 25.80   | 26.10     | 1.46      | 2.56              | 0.7610 | same    |
| 100  | fd_acid  | mean_intensity | 1.42    | 1.42      | 0.07      | 0.12              | 0.9660 | same    |
| 100  | fd_acid  | mean_age       | 46.57   | 47.38     | 5.44      | 9.54              | 0.7423 | same    |
| 100  | fd_blood | tiles          | 19.00   | 19.00     | 0.00      | 0.00              | 1.0000 | same    |
| 100  | fd_blood | sum_intensity  | 21.00   | 21.00     | 0.00      | 0.00              | 1.0000 | same    |
| 100  | fd_blood | mean_intensity | 1.11    | 1.11      | 0.00      | 0.00              | 1.0000 | same    |
| 100  | fd_blood | mean_age       | 398.16  | 398.16    | 0.00      | 0.00              | 1.0000 | same    |

0 of 24 comparisons differ after Holm correction.
