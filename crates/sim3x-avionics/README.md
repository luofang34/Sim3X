# sim3x-avionics

The avionics of the Sim3X flight display, without a display, a clock, a file or an operating
system. The documentation of the crate tells how a host drives them.

## Checklists on the memory card

The checklists come from a file `*.ace` in the root of the unit's memory card, and there may be only
one. It has the form that the checklist editor for the original displays writes. Without a file the
display has no checklists. A new card is given one with the lists of the aircraft, `chklist.ace`,
which can be changed with that editor, replaced or removed. A host that keeps no folder puts such a
new card in whenever the power comes on. If the card folder already exists, put one `*.ace` file in its root to enable checklists.

A file with a fault is not used at all: the page of the checklists says what is wrong with it. That
is also so for one of more than 256 KiB, with a line of more than 1000 bytes, more than 255 groups,
more than 255 lists in a group or more than 500 lines in a list.
