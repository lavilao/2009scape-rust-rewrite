# Travel in the native client

Talk to a captain, crew member or rug merchant, or click a canoe station or
spirit tree. Select the destination in the dialogue. A fare is paid from the
pack once the server checks the route, current position and requirements.
Click the gangplank after arriving on a ship's deck to reach the dock.

| Service | Route and requirements |
| --- | --- |
| Ferry | Captain Tobias and the seamen at Port Sarim sail to Karamja. Captain Barnaby at Ardougne sails to Brimhaven. Speak to a customs officer for the return. The regular fare is 30 coins. |
| Charter | Ask a Trader Crewmember at the docks. Prices depend on both ports. The same dialogue also opens the trading post. |
| Canoe | Bring a usable axe to the River Lum stations at Lumbridge, the Champions' Guild, Barbarian Village or Edgeville. Trips of one, two and three stops require 12, 27 and 42 Woodcutting respectively. The one-way trip to the Wilderness pond requires 57. |
| Magic carpet | Unequip your weapon. Shantay Pass serves Uzer, Bedabin Camp and north Pollnivneach. South Pollnivneach serves Nardah and Sophanem. A trip costs 200 coins before discounts. |
| Glider | The Grand Tree unlocks flights including Al Kharid, White Wolf Mountain, Karamja, the Grand Tree and the one-way Digsite landing. Feldip Hills also requires One Small Favour. |
| Spirit tree | Complete Tree Gnome Village for the four permanent trees. At 83 Farming, grow one additional tree from a spirit sapling at Port Sarim, Etceteria or Brimhaven. It grows over 59 hours, including time offline. |
| Lunar Isle | Lunar Diplomacy opens Lokar's crossing from Rellekka to Pirates' Cove. Board the ship there and speak to Captain Bentley. |

The native implementation uses instant journeys and a destination dialogue.
The server checks quest completion from the save. Until their respective
quest packages ship, quests absent from the journal cannot be completed in
normal play. Tests for these gates set the completion stage directly.
