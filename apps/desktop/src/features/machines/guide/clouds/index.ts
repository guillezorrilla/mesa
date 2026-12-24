import { aws } from './aws';
import { azure } from './azure';
import { google } from './google';
import { hetzner } from './hetzner';

export const CLOUDS = [google, aws, azure, hetzner] as const;
export type CloudId = (typeof CLOUDS)[number]['id'];
