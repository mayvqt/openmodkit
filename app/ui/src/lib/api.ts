import { convertFileSrc, invoke } from "@tauri-apps/api/core";

/** Steam's own artwork for a game, as file paths; any may be missing. */
export interface Art {
  hero: string | null;
  logo: string | null;
  cover: string | null;
}

/** A supported game and where it is installed, if it is. */
export interface Game {
  id: string;
  name: string;
  install_dir: string | null;
  art: Art;
}

/** An installed mod. Lists run from lowest to highest priority. */
export interface Mod {
  id: string;
  name: string;
  enabled: boolean;
}

/** A file several mods change differently; the last of `mods` wins. */
export interface Conflict {
  path: string;
  mods: string[];
}

/** An address the window can load a local picture from. */
export const picture = (path: string | null) => (path ? convertFileSrc(path) : undefined);

export const loadGames = () => invoke<Game[]>("games");
export const loadMods = (gameId: string) => invoke<Mod[]>("mods", { gameId });
export const installMod = (gameId: string, archive: string) => invoke<Mod>("install_mod", { gameId, archive });
export const removeMod = (gameId: string, modId: string) => invoke<void>("remove_mod", { gameId, modId });
export const saveOrder = (gameId: string, mods: Mod[]) =>
  invoke<void>("set_order", { gameId, order: mods.map((mod) => [mod.id, mod.enabled]) });
export const findConflicts = (gameId: string) => invoke<Conflict[]>("conflicts", { gameId });
export const play = (gameId: string) => invoke<void>("play", { gameId });
export const restore = (gameId: string) => invoke<void>("restore", { gameId });
export const writesToGameFolder = () => invoke<boolean>("writes_to_game_folder");
