import { z } from 'zod';
import { AGENT_NAMES } from './names.js';

export const AgentSchema = z.enum(AGENT_NAMES);
