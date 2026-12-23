/** Mesa on another computer, as this Mac knows it (`mesa machines`, CONTEXT.md, Machine). */
export type Machine = {
  name: string;
  /** Its name in the person's SSH config. */
  alias: string;
  /** The profile there. */
  profile: string;
} & CompanyRules;

/** On a company's Mac: its rules stop there, and that is said wherever a machine is. */
type CompanyRules = { companyRules?: 'not_applied'; company?: string };

export type MachineList = { machines: Machine[]; version: string } & CompanyRules;

export type MachineTest = Machine & {
  ok: boolean;
  /** What failed first, none when all is right. */
  step: 'ssh' | 'host' | 'mesa' | 'version' | null;
  message: string;
};
