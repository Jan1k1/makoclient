export const HEROES = [
  { id: "space", name: "Space", art: "space" },
  { id: "ocean", name: "Night ocean", art: "ocean", focus: "240,110", top: 30 },
  { id: "glow", name: "Glow" },
  { id: "grid", name: "Grid" },
  { id: "plain", name: "Plain" },
];

export const DEFAULT_HERO = "space";

export function heroById(id) {
  return (
    HEROES.find((hero) => hero.id === id) ??
    HEROES.find((hero) => hero.id === DEFAULT_HERO)
  );
}

export function applyHero(element, hero) {
  element.dataset.hero = hero.id;
  const art = element.querySelector(".banner-art");
  if (!art) return;
  delete art.dataset.art;
  delete art.dataset.focus;
  delete art.dataset.top;
  if (hero.art === undefined) return;
  art.dataset.art = hero.art;
  if (hero.focus !== undefined) art.dataset.focus = hero.focus;
  if (hero.top !== undefined) art.dataset.top = String(hero.top);
}
