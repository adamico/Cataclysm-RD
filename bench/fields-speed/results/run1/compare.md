seeds: 10 per side (1,13,2,21,3,34,5,55,8,89); comparisons: 108; family alpha 0.05 (Holm)
detection target: a mean shift of 1.25 pooled SD per test (alpha 0.05), 1.94 SD after Holm's first step (alpha 0.00046), 80% power

| turn | type           | metric         | BN mean | Rust mean | pooled SD | detectable (Holm) | p      | verdict       |
| ---- | -------------- | -------------- | ------- | --------- | --------- | ----------------- | ------ | ------------- |
| 25   | fd_bees        | tiles          | 1177.60 | 1184.20   | 11.26     | 21.88             | 0.2185 | same          |
| 25   | fd_bees        | sum_intensity  | 1179.60 | 1185.80   | 11.30     | 21.95             | 0.2512 | same          |
| 25   | fd_bees        | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 0.0551 | same          |
| 25   | fd_bees        | mean_age       | 6.31    | 6.51      | 0.21      | 0.40              | 0.0456 | same          |
| 25   | fd_electricity | tiles          | 12.10   | 12.90     | 11.54     | 22.41             | 0.8917 | same          |
| 25   | fd_electricity | sum_intensity  | 15.80   | 19.60     | 21.08     | 40.95             | 0.7297 | same          |
| 25   | fd_electricity | mean_intensity | 1.22    | 1.27      | 0.39      | 0.75              | 0.8759 | same (n 10/8) |
| 25   | fd_electricity | mean_age       | 4.66    | 3.87      | 3.61      | 7.02              | 0.6855 | same (n 10/8) |
| 25   | fd_fire        | tiles          | 18.90   | 18.70     | 1.58      | 3.07              | 0.8884 | same          |
| 25   | fd_fire        | sum_intensity  | 24.20   | 24.00     | 1.94      | 3.76              | 0.9088 | same          |
| 25   | fd_fire        | mean_intensity | 1.28    | 1.28      | 0.03      | 0.05              | 0.8217 | same          |
| 25   | fd_fire        | mean_age       | 262.18  | 269.91    | 18.86     | 36.63             | 0.4298 | same          |
| 25   | fd_gas_vent    | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same          |
| 25   | fd_gas_vent    | sum_intensity  | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 25   | fd_gas_vent    | mean_intensity | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 25   | fd_gas_vent    | mean_age       | 26.00   | 26.00     | 0.00      | 0.00              | 1.0000 | same          |
| 25   | fd_nuke_gas    | tiles          | 3.00    | 2.60      | 0.49      | 0.96              | 0.2105 | same          |
| 25   | fd_nuke_gas    | sum_intensity  | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 25   | fd_nuke_gas    | mean_intensity | 1.00    | 1.30      | 0.45      | 0.87              | 0.2105 | same          |
| 25   | fd_nuke_gas    | mean_age       | 64.20   | 57.80     | 10.68     | 20.75             | 0.2115 | same          |
| 25   | fd_shock_vent  | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same          |
| 25   | fd_shock_vent  | sum_intensity  | 2.20    | 2.50      | 0.67      | 1.30              | 0.5090 | same          |
| 25   | fd_shock_vent  | mean_intensity | 2.20    | 2.50      | 0.67      | 1.30              | 0.5090 | same          |
| 25   | fd_shock_vent  | mean_age       | 26.00   | 26.00     | 0.00      | 0.00              | 1.0000 | same          |
| 25   | fd_smoke       | tiles          | 5.00    | 5.40      | 0.76      | 1.48              | 0.3847 | same          |
| 25   | fd_smoke       | sum_intensity  | 6.00    | 6.00      | 0.00      | 0.00              | 1.0000 | same          |
| 25   | fd_smoke       | mean_intensity | 1.23    | 1.13      | 0.19      | 0.36              | 0.3334 | same          |
| 25   | fd_smoke       | mean_age       | 21.55   | 21.52     | 3.88      | 7.54              | 0.9888 | same          |
| 25   | fd_tear_gas    | tiles          | 2.90    | 2.40      | 0.54      | 1.05              | 0.1192 | same          |
| 25   | fd_tear_gas    | sum_intensity  | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 25   | fd_tear_gas    | mean_intensity | 1.05    | 1.40      | 0.45      | 0.87              | 0.1192 | same          |
| 25   | fd_tear_gas    | mean_age       | 24.05   | 22.80     | 3.53      | 6.85              | 0.4427 | same          |
| 25   | fd_toxic_gas   | tiles          | 77.70   | 76.30     | 2.85      | 5.54              | 0.3207 | same          |
| 25   | fd_toxic_gas   | sum_intensity  | 136.50  | 135.60    | 5.11      | 9.93              | 0.7313 | same          |
| 25   | fd_toxic_gas   | mean_intensity | 1.76    | 1.78      | 0.05      | 0.11              | 0.4027 | same          |
| 25   | fd_toxic_gas   | mean_age       | 220.86  | 220.80    | 17.72     | 34.41             | 0.9946 | same          |
| 50   | fd_bees        | tiles          | 1218.20 | 1218.20   | 6.32      | 12.28             | 1.0000 | same          |
| 50   | fd_bees        | sum_intensity  | 1220.00 | 1219.60   | 6.07      | 11.78             | 0.9157 | same          |
| 50   | fd_bees        | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 0.3914 | same          |
| 50   | fd_bees        | mean_age       | 20.70   | 21.30     | 0.88      | 1.70              | 0.1386 | same          |
| 50   | fd_electricity | tiles          | 7.20    | 5.30      | 10.03     | 19.47             | 0.6689 | same          |
| 50   | fd_electricity | sum_intensity  | 15.50   | 8.00      | 21.28     | 41.32             | 0.4694 | same          |
| 50   | fd_electricity | mean_intensity | 1.62    | 1.26      | 0.71      | 1.38              | 0.2887 | same (n 6/7)  |
| 50   | fd_electricity | mean_age       | 3.15    | 5.47      | 3.50      | 6.80              | 0.2764 | same (n 6/7)  |
| 50   | fd_fire        | tiles          | 21.80   | 21.20     | 1.62      | 3.15              | 0.4942 | same          |
| 50   | fd_fire        | sum_intensity  | 27.10   | 26.40     | 2.32      | 4.52              | 0.5668 | same          |
| 50   | fd_fire        | mean_intensity | 1.24    | 1.24      | 0.03      | 0.07              | 0.9502 | same          |
| 50   | fd_fire        | mean_age       | 410.42  | 406.13    | 26.91     | 52.26             | 0.7284 | same          |
| 50   | fd_gas_vent    | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same          |
| 50   | fd_gas_vent    | sum_intensity  | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 50   | fd_gas_vent    | mean_intensity | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 50   | fd_gas_vent    | mean_age       | 51.00   | 51.00     | 0.00      | 0.00              | 1.0000 | same          |
| 50   | fd_nuke_gas    | tiles          | 3.00    | 2.90      | 0.22      | 0.43              | 1.0000 | same          |
| 50   | fd_nuke_gas    | sum_intensity  | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 50   | fd_nuke_gas    | mean_intensity | 1.00    | 1.05      | 0.11      | 0.22              | 1.0000 | same          |
| 50   | fd_nuke_gas    | mean_age       | 92.53   | 87.93     | 9.51      | 18.48             | 0.2958 | same          |
| 50   | fd_shock_vent  | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same          |
| 50   | fd_shock_vent  | sum_intensity  | 2.70    | 2.40      | 0.50      | 0.97              | 0.3698 | same          |
| 50   | fd_shock_vent  | mean_intensity | 2.70    | 2.40      | 0.50      | 0.97              | 0.3698 | same          |
| 50   | fd_shock_vent  | mean_age       | 51.00   | 51.00     | 0.00      | 0.00              | 1.0000 | same          |
| 50   | fd_smoke       | tiles          | 5.40    | 5.40      | 0.70      | 1.36              | 1.0000 | same          |
| 50   | fd_smoke       | sum_intensity  | 5.50    | 5.40      | 0.70      | 1.37              | 1.0000 | same          |
| 50   | fd_smoke       | mean_intensity | 1.02    | 1.00      | 0.04      | 0.09              | 1.0000 | same          |
| 50   | fd_smoke       | mean_age       | 44.43   | 47.08     | 5.99      | 11.64             | 0.3387 | same          |
| 50   | fd_tear_gas    | tiles          | 3.00    | 2.70      | 0.34      | 0.66              | 0.2105 | same          |
| 50   | fd_tear_gas    | sum_intensity  | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 50   | fd_tear_gas    | mean_intensity | 1.00    | 1.15      | 0.17      | 0.33              | 0.2105 | same          |
| 50   | fd_tear_gas    | mean_age       | 54.13   | 47.97     | 9.01      | 17.50             | 0.1443 | same          |
| 50   | fd_toxic_gas   | tiles          | 97.90   | 95.20     | 4.14      | 8.04              | 0.1770 | same          |
| 50   | fd_toxic_gas   | sum_intensity  | 162.10  | 159.70    | 5.54      | 10.77             | 0.3634 | same          |
| 50   | fd_toxic_gas   | mean_intensity | 1.66    | 1.68      | 0.05      | 0.10              | 0.3758 | same          |
| 50   | fd_toxic_gas   | mean_age       | 224.14  | 225.95    | 18.83     | 36.57             | 0.8330 | same          |
| 100  | fd_bees        | tiles          | 1208.00 | 1205.90   | 8.29      | 16.10             | 0.5963 | same          |
| 100  | fd_bees        | sum_intensity  | 1209.80 | 1207.30   | 8.33      | 16.17             | 0.5262 | same          |
| 100  | fd_bees        | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 0.2488 | same          |
| 100  | fd_bees        | mean_age       | 48.70   | 50.03     | 2.69      | 5.22              | 0.2809 | same          |
| 100  | fd_electricity | tiles          | 7.40    | 11.40     | 11.95     | 23.20             | 0.4753 | same          |
| 100  | fd_electricity | sum_intensity  | 9.30    | 17.00     | 18.09     | 35.13             | 0.3592 | same          |
| 100  | fd_electricity | mean_intensity | 1.10    | 1.34      | 0.39      | 0.75              | 0.2851 | same (n 7/8)  |
| 100  | fd_electricity | mean_age       | 6.90    | 3.95      | 4.59      | 8.91              | 0.2288 | same (n 7/8)  |
| 100  | fd_fire        | tiles          | 23.30   | 23.90     | 2.01      | 3.91              | 0.5864 | same          |
| 100  | fd_fire        | sum_intensity  | 27.50   | 27.80     | 2.54      | 4.93              | 0.8604 | same          |
| 100  | fd_fire        | mean_intensity | 1.18    | 1.16      | 0.03      | 0.07              | 0.2855 | same          |
| 100  | fd_fire        | mean_age       | 648.09  | 621.60    | 43.58     | 84.63             | 0.1963 | same          |
| 100  | fd_gas_vent    | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same          |
| 100  | fd_gas_vent    | sum_intensity  | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 100  | fd_gas_vent    | mean_intensity | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 100  | fd_gas_vent    | mean_age       | 101.00  | 101.00    | 0.00      | 0.00              | 1.0000 | same          |
| 100  | fd_nuke_gas    | tiles          | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 100  | fd_nuke_gas    | sum_intensity  | 3.00    | 3.00      | 0.00      | 0.00              | 1.0000 | same          |
| 100  | fd_nuke_gas    | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same          |
| 100  | fd_nuke_gas    | mean_age       | 149.20  | 146.47    | 16.09     | 31.25             | 0.7262 | same          |
| 100  | fd_shock_vent  | tiles          | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same          |
| 100  | fd_shock_vent  | sum_intensity  | 2.20    | 2.20      | 0.63      | 1.23              | 1.0000 | same          |
| 100  | fd_shock_vent  | mean_intensity | 2.20    | 2.20      | 0.63      | 1.23              | 1.0000 | same          |
| 100  | fd_shock_vent  | mean_age       | 101.00  | 101.00    | 0.00      | 0.00              | 1.0000 | same          |
| 100  | fd_smoke       | tiles          | 0.50    | 0.30      | 0.51      | 0.98              | 0.6499 | same          |
| 100  | fd_smoke       | sum_intensity  | 0.50    | 0.30      | 0.51      | 0.98              | 0.6499 | same          |
| 100  | fd_smoke       | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same (n 5/3)  |
| 100  | fd_smoke       | mean_age       | 82.40   | 78.00     | 6.15      | 11.95             | 0.4519 | same (n 5/3)  |
| 100  | fd_tear_gas    | tiles          | 2.70    | 2.80      | 0.45      | 0.88              | 1.0000 | same          |
| 100  | fd_tear_gas    | sum_intensity  | 2.70    | 2.80      | 0.45      | 0.88              | 1.0000 | same          |
| 100  | fd_tear_gas    | mean_intensity | 1.00    | 1.00      | 0.00      | 0.00              | 1.0000 | same          |
| 100  | fd_tear_gas    | mean_age       | 106.75  | 97.90     | 15.91     | 30.90             | 0.2307 | same          |
| 100  | fd_toxic_gas   | tiles          | 111.80  | 112.30    | 4.62      | 8.97              | 0.8504 | same          |
| 100  | fd_toxic_gas   | sum_intensity  | 179.40  | 174.80    | 5.80      | 11.27             | 0.1012 | same          |
| 100  | fd_toxic_gas   | mean_intensity | 1.61    | 1.56      | 0.04      | 0.08              | 0.0204 | same          |
| 100  | fd_toxic_gas   | mean_age       | 234.83  | 220.13    | 14.03     | 27.24             | 0.0318 | same          |

0 of 108 comparisons differ after Holm correction.
