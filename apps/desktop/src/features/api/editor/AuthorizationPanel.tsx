import type { ApiAuthorization, ApiAuthScheme, ApiPair, ApiRequest } from '@mesa/core/browser';
import { CornerDownRight, LockOpen } from 'lucide-react';
import { useId } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { ErrorLine } from '@/components/status/ErrorLine';
import { Notice } from '@/components/status/Notice';
import { Muted } from '@/components/text/Muted';
import { AuthFrame } from './AuthFrame';
import type { AuthChoice } from './AuthTypeMenu';
import { CredentialFields } from './CredentialFields';
import { HeaderFields, type HeaderKind, readRow, startRow } from './HeaderFields';
import { isAuth, schemeLabels } from './send/authorization';
import { placements } from './send/schemes';
import type { Typed } from './send/useTypedAuth';
import { TokenForm } from './TokenForm';

const own = new Set<ApiAuthScheme>(['edgeGrid', 'asap', 'awsSigV4', 'ntlm']);
const abouts: Record<string, string> = {
  inherit: 'This request uses the authorization of its folder or collection.',
  digest: 'Mesa answers the server’s challenge, so a send can take two requests.',
  ntlm: 'Mesa answers the server’s challenge, so a send can take two requests.',
  signed: 'For a value another tool has already signed.',
  encoded: 'For a username and password that are already encoded.',
  oauth2Pkce: 'For a loopback test provider that redirects at once, without a browser.',
};
const generated = 'The authorization data is generated when you send the request.';

type Props = {
  headers: ApiPair[];
  auth?: ApiRequest['auth'];
  headersOnly?: boolean;
  /** What the parent does, when the request can inherit. */
  inherited?: string;
  rule?: ApiAuthorization[string];
  /** The API key in the URL, where the request has one to change. */
  query?: { key?: ApiPair };
  /** The fields' values. Without it only the type is chosen here. */
  typed?: Typed;
  onChange: (headers: ApiPair[], scheme?: ApiAuthScheme | 'inherit', queryKey?: ApiPair) => void;
};

export function AuthorizationPanel(props: Props) {
  const { headers, auth, headersOnly = false, inherited, rule, query, typed, onChange } = props;
  const id = useId();
  const rows = [...headers.filter(isAuth), ...(query?.key ? [query.key] : [])];
  const chosen = rows.length === 1 && rows[0] ? readRow(rows[0]) : undefined;
  const custom = rows.length > 0 && !chosen;
  const inQuery = !!query?.key;

  function put(next?: ApiPair, scheme?: ApiAuthScheme | 'inherit', toQuery = false) {
    const others = headers.filter((row) => !isAuth(row));
    const at = headers.findIndex(isAuth);
    if (next && !toQuery) others.splice(at < 0 ? others.length : at, 0, next);
    onChange(others, scheme, toQuery ? next : undefined);
  }

  const schemes = Object.entries(schemeLabels) as [ApiAuthScheme, string][];
  const offered = headersOnly
    ? []
    : schemes.filter(([kind]) => kind !== 'oauth2Pkce' || auth === kind);
  const groups: AuthChoice[][] = [
    inherited ? [['inherit', 'Inherit auth from parent']] : [],
    [
      ['key', 'API Key'],
      ...offered.slice(0, 1),
      ['bearer', 'Bearer Token'],
      ...offered.slice(1).filter(([kind]) => !own.has(kind)),
    ],
    offered.filter(([kind]) => own.has(kind)),
    [
      ...(headersOnly || chosen?.kind === 'encoded'
        ? [['encoded', 'Basic Auth (Base64)'] as const]
        : []),
      ['signed', 'Signed header'],
      ['none', 'No Auth'],
    ],
  ];
  const value = auth ?? (custom ? 'custom' : (chosen?.kind ?? 'none'));
  const title =
    groups.flat().find(([kind]) => kind === value)?.[1] ??
    (value === 'custom' ? 'Custom' : 'Choose a type');
  // A parent's rule is changed there, and its values are typed here.
  const scheme =
    auth === 'inherit'
      ? typeof rule === 'string' && rule !== 'none'
        ? rule
        : undefined
      : auth === 'blocked'
        ? undefined
        : auth;
  const parent = auth === 'inherit' && typeof rule === 'object' ? readRow(rule) : undefined;
  const header = auth === 'inherit' ? parent : auth ? undefined : chosen;
  const spot = scheme && placements[scheme];
  const place =
    spot && typed?.credentials
      ? {
          url: spot.url,
          on: !!typed.credentials.query,
          change: (url: boolean) =>
            typed.setCredentials({ ...typed.credentials, query: url ? spot.on : undefined }),
        }
      : value === 'key' && query && chosen
        ? {
            url: 'Query params',
            on: inQuery,
            change: (url: boolean) =>
              put({ ...chosen.row, key: url ? 'api_key' : startRow.key.key }, undefined, url),
          }
        : undefined;
  const asks = !!(scheme || header);
  const bare = value === 'none' || (auth === 'inherit' && !(asks && typed));
  return (
    <AuthFrame
      value={value}
      title={title}
      groups={groups}
      place={place}
      bare={bare}
      about={abouts[value] ?? (value === 'none' || value === 'custom' ? undefined : generated)}
      onChange={(kind) => {
        if (kind === 'none') put();
        else if (Object.hasOwn(startRow, kind)) put(startRow[kind as HeaderKind]);
        else put(undefined, kind as ApiAuthScheme | 'inherit');
      }}
    >
      {value === 'none' && (
        <CenteredState
          icon={LockOpen}
          title="No Auth"
          message="This request does not use any authorization."
        />
      )}
      {auth === 'inherit' &&
        (bare ? (
          <CenteredState icon={CornerDownRight} title={title} message={inherited} />
        ) : (
          <Muted>
            {inherited}
            {scheme && `: ${schemeLabels[scheme]}`}
          </Muted>
        ))}
      {auth === 'blocked' && (
        <ErrorLine>Imported authorization is unavailable. Choose a type before sending.</ErrorLine>
      )}
      {value === 'custom' && (
        <p>
          Custom authorization. Edit it in Headers or choose a type to replace all authorization
          headers.
        </p>
      )}
      {typed?.moved && asks && (
        <Notice tone="warning" title={`The values you typed are for ${typed.moved}`}>
          Type them again to use them with {typed.destination || 'the new address'}.
        </Notice>
      )}
      {scheme && typed?.credentials && (
        <CredentialFields
          key={scheme}
          idPrefix={id}
          scheme={scheme}
          credentials={typed.credentials}
          change={typed.setCredentials}
        />
      )}
      {scheme === 'oauth2' && typed && <TokenForm id={id} typed={typed} />}
      {header && !bare && (
        <HeaderFields
          id={id}
          chosen={header}
          query={inQuery}
          typed={typed}
          put={auth === 'inherit' ? undefined : (row) => put(row, undefined, inQuery)}
        />
      )}
      <ErrorLine className="text-xs">{asks && typed?.error}</ErrorLine>
      {asks && !bare && (
        <Muted size="xs">
          {typed
            ? 'Values are saved encrypted on this Mac, apart from the request, and go to one address only. Type {{ to use a variable.'
            : 'The values are typed on each request that uses this.'}
        </Muted>
      )}
    </AuthFrame>
  );
}
