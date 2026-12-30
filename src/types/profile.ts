export interface Profile {
  id: string;
  /** Empty only for a default profile the user has not named. */
  name: string;
}

export interface ProfileList {
  profiles: Profile[];
  active: string;
}

export interface ArchiveInfo {
  encrypted: boolean;
  folder: string;
}

export const DEFAULT_PROFILE = "default";
