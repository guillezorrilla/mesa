import { aws } from './aws';
import { azure } from './azure';
import { hetzner } from './hetzner';

export const CLOUDS = [aws, azure, hetzner] as const;
export type CloudId = (typeof CLOUDS)[number]['id'];
