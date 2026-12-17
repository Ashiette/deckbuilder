// French for the texts the rules modules write themselves (table.ts, playmat.ts, history.ts). Those
// modules keep English defaults so Node's tests can load them without this folder; index.ts puts
// these in when the app is in French.
import type { TableText } from "$lib/table";
import type { PlaymatText } from "$lib/playmat";

export const frTable: TableText = {
  modes: {
    ffa: ["Chacun pour soi", "Chaque joueur pour soi ; le dernier en jeu gagne."],
    "2hg": [
      "Géant bicéphale",
      "Deux équipes de deux. Chaque équipe partage ses points de vie (60) et ses marqueurs poison (perdue à 15) et joue ses tours ensemble. 21 blessures d'un même commandant à l'un des deux joueurs et l'équipe perd.",
    ],
    teams: ["Équipes", "Deux équipes assises A B A B, chaque joueur avec ses points de vie et son tour. Une équipe gagne quand tous ses adversaires sont éliminés."],
    emperor: [
      "Empereur",
      "Deux équipes de trois ; celui du milieu de chaque équipe est son empereur. Éliminer l'autre empereur pour gagner. D'habitude chaque joueur n'atteint que ses voisins (les empereurs à deux places).",
    ],
    star: ["Étoile", "Cinq joueurs, chacun contre les deux d'en face ; ses voisins sont ses alliés. Gagner quand ses deux ennemis sont éliminés."],
    archenemy: ["Archenemy", "La place 1 est l'archenemy, contre tous les autres réunis en une équipe. L'archenemy commence."],
  },
  archenemy: "Archenemy",
  emperor: "Empereur",
  general: "Général",
  team: (letter) => `Équipe ${letter}`,
  teamLoss: (why) => `équipe : ${why}`,
  emperorLost: "son empereur a perdu",
  zeroLife: "0 point de vie",
  damageFrom: (n, name) => `${n} blessures de ${name}`,
  poisonN: (n) => `${n} marqueurs poison`,
  theirCommander: (name) => `commandant de ${name}`,
  undone: (label) => `Annulé : ${label}`,
  life: "PV",
  lifeFrom: (name) => `PV (${name})`,
  damageUnit: (name) => `blessures de commandant de ${name}`,
  counters: { poison: "poison", energy: "énergie", experience: "expérience", rad: "rad" },
  casts: (who, n) => `${who} : commandant lancé ${n} fois`,
  nobodyMonarch: "Personne n'est le monarque",
  nobodyInitiative: "Personne n'a l'initiative",
  isMonarch: (who) => `${who} est le monarque`,
  takesInitiative: (who) => `${who} prend l'initiative`,
  itIs: (when) => (when === "day" ? "C'est le jour" : "C'est la nuit"),
  dayNightOff: "Jour et nuit désactivés",
  turnOf: (who) => `Tour de ${who}`,
  planar: { planeswalk: "Planeswalk", chaos: "Chaos", blank: "vide" },
  planarDie: (face, cost) => `Dé planaire → ${face}${cost ? ` (coût ${cost})` : ""}`,
  turnN: (n) => `Tour ${n}`,
};

export const frPlaymat: PlaymatText = {
  zones: { library: "Bibliothèque", hand: "Main", battlefield: "Champ de bataille", graveyard: "Cimetière", exile: "Exil", command: "Zone de commandement" },
  zonesLower: { library: "bibliothèque", hand: "main", battlefield: "champ de bataille", graveyard: "cimetière", exile: "exil", command: "zone de commandement" },
  newGame: "Nouvelle partie : 7 cartes piochées.",
  drew: (n) => (n === 1 ? "Une carte piochée." : `${n} cartes piochées.`),
  mulligan: (n, size) => `Mulligan ${n} : nouvelle main de ${size}.`,
  kept: (n) => `${n} cartes gardées.`,
  tokenGone: (name) => `${name} (jeton) a quitté le champ de bataille et disparaît.`,
  libraryBottom: "le dessous de la bibliothèque",
  libraryTop: "le dessus de la bibliothèque",
  moved: (name, from, to) => `${name} : ${from} → ${to}.`,
  cast: (name) => `${name} lancé.`,
  untapDraw: (turn) => `Tour ${turn} : dégagement, une carte piochée.`,
  shuffled: "Bibliothèque mélangée.",
  milled: (n, names) => `${n} meulée${n > 1 ? "s" : ""} : ${names}.`,
  coin: (heads) => `Pièce : ${heads ? "pile" : "face"}.`,
  rolled: (sides, n) => `Dé à ${sides} faces : ${n}.`,
  zombieName: (name) => `${name} (copie Zombie)`,
  created: (name, zombie) => (zombie ? `Copie Zombie de ${name} créée.` : `Jeton ${name} créé.`),
};

export const frHistory = { noDeck: "Aucun deck", players: (n: number) => `${n} joueurs`, locale: "fr-FR" };
