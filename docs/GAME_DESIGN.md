# VOIDFALL — Game Design Document

## 1. Core Loop
1. Select Character (Vael, Lyra, Kael) & Biome (Forgotten Forest, Ancient Ruins, Volcanic Wasteland).
2. Enter procedural arena (`1600×1600` world units, camera `480×270`).
3. Move with WASD / Arrow Keys / Left Stick; Dash / Active Ability with `Space` / `Shift`.
4. Weapons auto-fire based on cooldown & targeting rules (nearest, directional, orbital, AoE, chain, turret).
5. Defeat enemies -> drop XP gems (Blue = 1, Green = 5, Purple = 25) & Gold/Void Shards & Health Orbs.
6. Collect XP -> Level Up -> Pause & choose 1 of 3–4 randomized upgrades (New Weapon, Weapon Level-Up, Passive Item, or **Weapon Evolution** when weapon is Lv 5+ and matching passive is owned).
7. Survive escalating waves:
   - `0:00–1:30`: Void Mites & Shadow Stalkers
   - `1:30–3:00`: Rift Spitters & Obsidian Golems
   - `3:00`: **Mini-Boss — Void Harbinger**
   - `3:00–6:00`: Volatile Husks, Aegis Constructs, Cult Acolytes, Dread Knights (Elites)
   - `6:00`: **Second Mini-Boss Wave**
   - `10:00`: **Major Boss — Archon of Ashes** (Multi-phase telegraphed boss fight).
8. Victory or defeat grants **Void Shards** for permanent meta-progression upgrades, character unlocks, and achievements.
