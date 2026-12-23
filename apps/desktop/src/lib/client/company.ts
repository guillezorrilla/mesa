import type {
  CompanyCheck,
  CompanyFile,
  CompanyPartId,
  CompanyScreen,
  CompanySetup,
  CompanyWelcome,
  Config,
} from '@mesa/core';
import { command, commandWith, commandWithStdin } from './spec';

/** Whose setup: a team's, or everyone's without one. */
type Of = { team?: string };
const of = ({ team }: Of) => (team ? [`--team=${team}`] : []);

/** Setting Mesa up for a company (CONTEXT.md, Company setup), and what its people are told. */
export const companyCommands = {
  'company.show': commandWith<Of, CompanySetup>((args) => ['company', ...of(args)]),
  'company.parts': commandWith<Of & { name: string; parts: CompanyPartId[] }, CompanySetup>(
    ({ name, parts, ...args }) => [
      'company',
      'parts',
      `--name=${name}`,
      ...of(args),
      '--',
      ...parts,
    ],
  ),
  /** The answers go on stdin, as one may be a secret. */
  'company.set': commandWithStdin<
    Of & { part: CompanyPartId; answers: Record<string, unknown> },
    CompanySetup
  >(
    ({ part, ...args }) => ['company', 'set', ...of(args), '--', part],
    ({ answers }) => JSON.stringify(answers),
  ),
  /** Tries a part for real; `key` is for the record's place alone, and is not kept. */
  'company.check': commandWithStdin<Of & { part: CompanyPartId; key?: string }, CompanyCheck>(
    ({ part, ...args }) => ['company', 'check', ...of(args), '--', part],
    ({ key }) => key ?? '',
  ),
  'company.preview': commandWith<
    Of,
    { screen: CompanyScreen; settings: Pick<Config, 'managed' | 'managedOnly'> }
  >((args) => ['company', 'preview', ...of(args)]),
  'company.file': commandWith<Of & { product: string }, CompanyFile>(({ product, ...args }) => [
    'company',
    'file',
    `--for=${product}`,
    ...of(args),
  ]),
  'company.team': commandWith<{ team: string }, CompanySetup>(({ team }) => [
    'company',
    'team',
    '--',
    team,
  ]),
  'company.team.remove': commandWith<{ team: string }, { teams: string[] }>(({ team }) => [
    'company',
    'team',
    '--remove',
    '--',
    team,
  ]),
  'company.welcome': command<CompanyWelcome>('company', 'welcome'),
  /** The person read it: makes the work profile and turns on what sends the record, where asked. */
  'company.continue': command<CompanyWelcome>('company', 'welcome', '--continue'),
};
