const ROSTER = [
  {
    id: "vael",
    name: "Vael, the Voidblade",
    title: "Rift Assassin",
    sprite: "../assets/svg/characters/vael_idle_0.svg",
    desc: "Swift void-touched duelist who carves through swarms with crescent blades.",
    stats: "HP 100 | SPD 98 | ARM 1 | Phase Dash"
  },
  {
    id: "lyra",
    name: "Lyra, the Starweaver",
    title: "Astral Arcanist",
    sprite: "../assets/svg/characters/lyra_idle_0.svg",
    desc: "Channels homing starlight bolts and unleashes shockwaves of cosmic force.",
    stats: "HP 85 | SPD 92 | AREA +15% | Nova Pulse"
  },
  {
    id: "kael",
    name: "Kael, the Ironclad",
    title: "Bastion Warden",
    sprite: "../assets/svg/characters/kael_idle_0.svg",
    desc: "Heavily armored vanguard surrounded by orbiting runic sigils.",
    stats: "HP 140 | SPD 82 | ARM 3 | Aegis Slam"
  }
];

const WEAPONS = [
  { id: "void_cleave", name: "Void Cleave", desc: "Sweeps a razor-sharp void crescent.", evo: false },
  { id: "astral_bolt", name: "Astral Bolt", desc: "Fires homing starlight bolts.", evo: false },
  { id: "orbiting_sigils", name: "Orbiting Sigils", desc: "Runic blades orbit around you.", evo: false },
  { id: "chain_arc", name: "Chain Arc", desc: "Lightning arcs between clustered foes.", evo: false },
  { id: "eclipse_rend", name: "Eclipse Rend", desc: "Evolved: 360-degree twin void crescents.", evo: true },
  { id: "starfall_barrage", name: "Starfall Barrage", desc: "Evolved: Rapid piercing astral volleys.", evo: true },
  { id: "abyssal_halo", name: "Abyssal Halo", desc: "Evolved: Six blazing obsidian blades.", evo: true },
  { id: "tempest_conduit", name: "Tempest Conduit", desc: "Evolved: Forked storm arcs that stun.", evo: true }
];

const rosterGrid = document.getElementById("roster-grid");
ROSTER.forEach((c) => {
  const el = document.createElement("article");
  el.className = "card";
  el.innerHTML = `
    <div class="card-top">
      <img src="${c.sprite}" alt="${c.name}" width="48" height="48" class="pixel-art">
      <div>
        <h3>${c.name}</h3>
        <div class="sub">${c.title}</div>
      </div>
    </div>
    <p>${c.desc}</p>
    <div class="stat-line">${c.stats}</div>
  `;
  rosterGrid.appendChild(el);
});

const arsenalGrid = document.getElementById("arsenal-grid");
WEAPONS.forEach((w) => {
  const el = document.createElement("article");
  el.className = `weapon-card${w.evo ? " evo" : ""}`;
  el.innerHTML = `
    <img src="../assets/svg/weapons/${w.id}.svg" alt="${w.name}" width="32" height="32" class="pixel-art">
    <h4>${w.name}</h4>
    <p>${w.desc}</p>
  `;
  arsenalGrid.appendChild(el);
});
