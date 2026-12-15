import { z } from 'zod';
import { plain } from './notion.js';

// A Notion page's properties (developers.notion.com/reference/page-property-values): a database
// row's columns, which an import lists above its content, and its title.

/** One property's value: its `type`, and the value under the key of that name. */
const propertySchema = z.object({ type: z.string() }).passthrough();
export const propertiesSchema = z.record(z.string(), propertySchema);
type Properties = z.infer<typeof propertiesSchema>;

/** The page's title: its one `title` property. */
export const pageTitle = (properties: Properties) =>
  plain(Object.values(properties).find((p) => p.type === 'title')?.title);
