# Cut planning

The planner turns an order (garments per size and colour) into lays. A lay has one marker with a size ratio, and a number of plies per colour. Several colours may lie in one lay, because the marker is the same for all of them.

## What a plan has to satisfy

- Every size and colour stays within the accepted shortage and surplus. This is checked again with whole numbers after planning, so rounding inside a solver cannot break it.
- No lay has more plies than the knife can cut, and no marker is longer than the table.
- Face to face, plies come in twos, and the ratio counts garments per two plies.

## What is minimised

```text
sum over lays: plies x (marker length + end loss)  +  number of lays x cost of a lay
```

The cost of a lay is given as a length of cloth: how much cloth may be spent to save the work of one more lay.

## Lengths

The length of a marker is only known after nesting. Planning therefore runs in rounds. It starts with estimates, has the markers of the best plans nested, corrects the other estimates by what it learned, and plans again. It ends when the plans only use markers that were really nested. A plan is never shown with a guessed length.

If the budget for nesting is spent earlier, the planner chooses among the markers that it has, and says that the plan is not stable.

## Two ways to solve it

| | Small orders | Larger orders |
|---|---|---|
| When | up to 60 possible ratios | more than that |
| How | integer model (`microlp`) | simulated annealing over ratios and plies |
| Result | proven, for the given lengths | not proven |

On a test order with four sizes, two colours and 860 garments, the integer model with all ratios never got away from its starting plan of 23 lays within 4,000 nodes. The annealing finds plans with four or five lays in about 0.1 s per number of lays. The lower limit for that order is four.

The tests compare the exact way with brute force on tiny orders, and the annealing with the exact way on orders that both can solve. There it stays within 1 % of the proven cost.

At most 20,000 ratios are considered. If there are more, single sizes and the ratios closest to the mix of the order are kept, and the result says that not all ratios were considered.

## Alternatives

Next to the best plan there are up to two others. Each of them needs less cloth or fewer lays than the others. If the order leaves no such choice, there are fewer plans; none is made up.
