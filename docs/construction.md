# Construction in the native world

## Your first house

1. Take 2,700 coins and eight or more free inventory slots to the portal at Rimmington (2953, 3224) or Taverley (2893, 3465). Type `::house` outside the house for directions.
2. Select **Buy house** for 1,000 coins. Both portals lead to the same house. It starts with a garden and a permanent exit portal.
3. Choose **Construction supplies** at the entrance to buy a hammer and saw for 200 coins. Buy five planks and five steel nails for 500 coins.
4. Choose **Enter in building mode**. Click a wooden plot sign beyond a doorway and choose **Parlour** for 1,000 coins. Your character walks over to the sign.
5. Click the chair space in the new parlour and build a **Crude wooden chair**. Two planks and two nails become a chair and 58 base Construction XP. The tools stay in your pack.
6. Open the garden portal or type `::house` to leave or switch building mode. In normal mode the chair restores 10 run energy. In building mode, clicking furniture lets you remove it without a refund.

## Rooms and furniture

The private grid has 25 plots. Each new room must share a wall with a room you own. Each has one working furniture space. Bring a hammer and saw for woodworking. Ordinary planks use one steel nail each. Oak planks are sold in bundles of five for 1,250 coins and need no nails.

| Room | Level | Price in coins | Furniture and effects |
| --- | ---: | ---: | --- |
| Garden | 1 | 1,000 | A new exit portal costs 1,000 coins and takes you back to the entrance you used. |
| Parlour | 1 | 1,000 | Crude wooden chair at level 1, wooden chair at level 8 or oak chair at level 19. Each restores run energy. |
| Workshop | 15 | 10,000 | A level 17 workbench costs five planks and five nails. Make chair flatpacks in normal mode and fit them at a parlour hotspot. XP is awarded once, when the flatpack is made. |
| Chapel | 45 | 50,000 | A level 45 oak altar costs four oak planks. Recharge Prayer or offer bones and big bones for 1.5 times the ordinary burial XP before rounding and world rates. |

The server saves ownership, rooms and furniture in SQLite. Logging out inside a house places you by the entrance on your next login. Your next visit receives a private plot. Other players cannot enter, build in or walk into it. Dropping items, lighting fires and laying traps require leaving the house.

## Native scope

The native client draws room floors, cutaway walls, portals, plot signs and furniture from procedural geometry. The grid, portal supply bundles and prices are native design choices. The implementation covers the four rooms above, one floor and private visits. It does not include guest access, staff, room relocation or a full furniture catalogue.
