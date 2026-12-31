
const usage = `Usage: node api.mjs <operation> [--path.<name> value] [--query.<name> value]
  [--headers.<name> value] [--body text] [--base url]

The server comes from --base or API_BASE_URL. Put a sign-in in API_AUTHORIZATION, which is sent as
the Authorization header, so it stays out of the shell history. Run list to see the operations.`;

function listed() {
  return Object.entries(operations)
    .map(([name, o]) => `${name}  ${o.method} ${o.url}  ${o.required.map((f) => `--${f}`).join(' ')}`)
    .join('\n');
}

function parse(args) {
  const input = { path: {}, query: {}, headers: {} };
  let base = process.env.API_BASE_URL;
  for (let i = 0; i < args.length; i += 2) {
    const [, place, name] = /^--(path|query|headers|body|base)(?:\.(.+))?$/.exec(args[i]) ?? [];
    const value = args[i + 1];
    const named = place in input;
    if (!place || value === undefined || named !== Boolean(name)) {
      throw new TypeError(`Cannot read ${args[i]}`);
    }
    if (place === 'base') base = value;
    else if (place === 'body') input.body = value;
    else if (place === 'query' && name in input.query) {
      input.query[name] = [input.query[name], value].flat();
    } else input[place][name] = value;
  }
  return { base, input };
}

async function main([name, ...args]) {
  if (!name || name === 'help' || name === '--help') return console.log(usage);
  if (name === 'list') return console.log(listed());
  try {
    if (!Object.hasOwn(operations, name)) throw new TypeError(`No operation ${name}`);
    const { base, input } = parse(args);
    const authorization = process.env.API_AUTHORIZATION;
    const client = createClient({ baseUrl: base, headers: authorization ? { authorization } : {} });
    const { data } = await client[name](input);
    console.log(typeof data === 'string' ? data : JSON.stringify(data, null, 2));
  } catch (error) {
    console.error(error.message);
    if (error instanceof ApiError) {
      console.error(typeof error.body === 'string' ? error.body : JSON.stringify(error.body));
    }
    // 2 for a command that could not be sent, 1 for one that failed.
    process.exitCode = error instanceof TypeError && error.message !== 'fetch failed' ? 2 : 1;
  }
}

await main(process.argv.slice(2));
