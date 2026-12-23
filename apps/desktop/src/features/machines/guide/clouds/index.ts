import { aws } from './aws';
import { azure } from './azure';
import { google } from './google';
import { hetzner } from './hetzner';
import { own } from './own';

export const CLOUDS = [google, aws, azure, hetzner, own] as const;
export type CloudId = (typeof CLOUDS)[number]['id'];
