# TODO

## 2. Get new example to have similar output to this

```
Consider the following grammar, which is not LL(1):

S → S + E | E
E → n | ( S )

Given the input (1) + 2, the Earley parser proceeds as follows:

Set   Item          Pos   Reason                 Step #
I0
      S' → . S      0     initial item           1
      S → . S + E   0     predict S              2 (from 1)
      S → . E       0     predict S              3 (from 1 and also from 2)
      E → . n       0     predict E              4 (from 3)
      E → . ( S )   0     predict E              5 (from 3)
I1
      E → ( . S )   0     scan (                 6 (from 5)
      S → . S + E   1     predict S              7 (from 6)
      S → . E       1     predict S              8 (from 6 and also from 7)
      E → . n       1     predict E              9 (from 8)
      E → . ( S )   1     predict E             10 (from 8)
I2
      E → n .       1     scan 1                11 (from 9)
      S → E .       1     complete E            12 (from 11, 8)
      E → ( S . )   0     complete S            13 (from 12, 6)
      S → S . + E   1     complete S            14 (from 12, 7)
I3
      E → ( S ) .   0     scan )                15 (from 13)
      S → E .       0     complete E            16 (from 15, 3)
      S' → S .      0     complete S            17 (from 16, 1)
      S → S . + E   0     complete S            18 (from 16, 2)
I4
      S → S + . E   0     scan +                19 (from 18)
      E → . n       4     predict E             20 (from 19)
      E → . ( S )   4     predict E             21 (from 19)
I5
      E → n .       4     scan 2                22 (from 20)
      S → S + E .   0     complete E            23 (from 22, 19)
      S' → S .      0     complete S: success!  24 (from 23, 1)
      S → S . + E   0     complete S            25 (from 23, 2)
```

## 3. Better UX (collapsible, navbar, etc)

## 4. Ambiguous SPPF trees navigation

## 5. Single text output for copy/pasting