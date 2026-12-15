/** A List, with how many tasks ClickUp counts in it. */
export type ClickupList = { id: string; name: string; tasks?: number };
export type ClickupFolder = { id: string; name: string; lists: ClickupList[] };
export type ClickupSpace = {
  id: string;
  name: string;
  /** Its color in ClickUp, hex. */
  color?: string;
  folders: ClickupFolder[];
  /** Its Lists outside any Folder. */
  lists: ClickupList[];
};
export type ClickupWorkspace = { id: string; name: string; spaces: ClickupSpace[] };

/** A saved ClickUp view of tasks: its type (List, Board...), and where it is kept. */
export type ClickupSavedView = {
  id: string;
  name: string;
  type: string;
  workspace: string;
  /** Everything, or the Space it is in. */
  where: string;
};
