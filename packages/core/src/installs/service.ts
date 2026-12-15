export type InstallStatus = { id: string | null; enabled: boolean; lastSentAt: string | null };
/** What a switch answers; `erased` only when off asked the broker to erase this install. */
export type InstallSwitch = InstallStatus & { erased?: boolean };
