/** `mesa audit status`: where the company's Audit log goes (CONTEXT.md), and what waits. */
export type AuditStatus = {
  /** None when the company collects none, or while its settings cannot be used. */
  sink: { kind: string; to: string } | null;
  managed: boolean;
  lastSent: string | null;
  /** Records not sent yet. */
  pending: number;
  /** Sessions and Receipts moved here from another profile, kept out of the log until the person lets
   * them in (`mesa audit include`). */
  held?: number;
  lastError: string | null;
  /** Whom the company says uses this Mac. */
  person: string | null;
  /** The profiles the company collects. */
  profiles?: string[];
  /** Whether this profile is one of them. */
  sends?: boolean;
  /** Whether what sends each hour is installed. */
  scheduler?: boolean;
};
