import type { ApiExchange, ApiResponse } from '@mesa/core/browser';
import { GitCompare } from 'lucide-react';
import { prettyJson } from '../prettyJson';
import type { Exchanges } from './useExchanges';

function rows(values: Record<string, string>) {
  return (
    <dl className="divide-y">
      {Object.entries(values).map(([title, value]) => (
        <div key={title} className="grid grid-cols-[min(38%,140px)_minmax(0,1fr)] gap-3 py-2">
          <dt className="text-muted-foreground">{title}</dt>
          <dd className="break-words">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

const phases: Record<string, string> = {
  dns: 'DNS',
  connect: 'Connect',
  tls: 'TLS',
  waiting: 'Waiting',
  download: 'Download',
};

function Timing({ exchange: x, total }: { exchange: ApiExchange; total: number }) {
  const s = x.settings;
  const on = (v?: boolean) => (v ? 'On' : 'Off');
  return (
    <>
      {x.hops.map((hop, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: Hop order is immutable.
        <div key={i} className="mb-4">
          <h4 className="font-medium">
            Hop {i + 1} / {hop.method} / {hop.protocol} / {hop.status}
          </h4>
          {hop.timing ? (
            Object.entries(hop.timing).map(([phase, ms]) => (
              <div
                key={phase}
                className="my-2 grid grid-cols-[min(35%,100px)_minmax(0,1fr)_auto] items-center gap-2"
              >
                <span>{phases[phase]}</span>
                <meter
                  aria-label={phase}
                  className="w-full"
                  value={ms}
                  max={Math.max(total, ms, 1)}
                />
                <span className="text-right tabular-nums">{ms} ms</span>
              </div>
            ))
          ) : (
            <p>Phase timing unavailable.</p>
          )}
        </div>
      ))}
      <h4 className="font-medium">Settings at send</h4>
      {rows({
        'HTTP version': s.httpVersion,
        'Request timeout': `${s.timeoutMs} ms`,
        'Connect timeout': `${Math.min(s.connectMs ?? s.timeoutMs, s.timeoutMs)} ms`,
        Redirects: s.followRedirects
          ? 'Same origin, up to ' +
            s.maxRedirects +
            ' hops' +
            (s.keepMethod ? ', keep method' : '') +
            (s.stripReferer ? ', remove Referer' : '')
          : 'Off',
        Proxy: s.proxy ? 'HTTP tunnel' : 'Direct',
        TLS: x.secure ? (s.tls ?? 'Default') : 'No TLS',
        Certificate: !x.secure
          ? 'None'
          : s.verifyTls
            ? s.privateCa
              ? 'Private CA'
              : 'System trust'
            : 'Verification off',
        'Client certificate': on(s.clientCert),
        'Unix socket': on(s.unixSocket),
        Compression: on(s.compression),
        Revalidate: on(s.noCache),
        Cookies: on(s.cookies),
      })}
    </>
  );
}

function Comparison({ result, exchanges }: { result: ApiResponse; exchanges?: Exchanges }) {
  const base = exchanges?.baseline;
  if (!base?.response) return <p>Send this request again to compare runs.</p>;
  const before = base.response;
  return (
    <div className="space-y-3">
      <h4 className="flex items-center gap-2 font-medium">
        <GitCompare className="size-4" />
        {base.pinned ? 'Pinned response' : 'Other response'} / HTTP {before.status} to HTTP{' '}
        {result.status}
      </h4>
      {before.exchange?.originId &&
        result.exchange?.originId &&
        before.exchange.originId !== result.exchange.originId && (
          <p className="text-state-waiting">Destination origin changed.</p>
        )}
      {[before, result].map((r, i) => (
        <div key={i === 0 ? 'baseline' : 'selected'} className="space-y-1">
          <p>
            {i === 0 ? 'Baseline' : 'Selected'} / {r.elapsedMs} ms / {r.bytes} B /{' '}
            {r.exchange?.method} {r.exchange?.route}
            {r.exchange && ` / ${r.exchange.inputBytes} B sent`}
          </p>
          {r.outcomes?.map(({ label, passed }, n) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: Tests can repeat.
            <p key={n}>
              {passed ? 'Passed' : 'Failed'} / {label}
            </p>
          ))}
          <pre
            className={
              'overflow-auto whitespace-pre-wrap rounded-md bg-panel p-3 [overflow-wrap:anywhere] ' +
              (i === 0 ? 'text-state-failed' : 'text-state-idle')
            }
          >
            {i === 0 ? '- ' : '+ '}
            {prettyJson(r.body) ?? r.body}
          </pre>
        </div>
      ))}
      {before.body === result.body && <p>Response bodies match.</p>}
    </div>
  );
}

export function ExchangePanel({
  tab,
  result,
  exchanges,
}: {
  tab: string;
  result: ApiResponse;
  exchanges?: Exchanges;
}) {
  const x = result.exchange;
  if (tab === 'Compare') return <Comparison result={result} exchanges={exchanges} />;
  if (tab === 'Tests')
    return result.outcomes?.length ? (
      result.outcomes.map(({ label, passed }, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: Tests can repeat.
        <p className="flex gap-3 border-b py-2" key={i}>
          <span className={passed ? 'text-state-idle' : 'text-state-failed'}>
            {passed ? 'Passed' : 'Failed'}
          </span>
          {label}
        </p>
      ))
    ) : (
      <p>No tests ran for this response.</p>
    );
  if (tab === 'Cookies') {
    const names = x?.hops.flatMap((h) => h.cookies) ?? [];
    const received = result.headers.filter((h) => h.key === 'set-cookie');
    return (
      <div className="space-y-2">
        <h4 className="font-medium">Request cookies</h4>
        <p>
          {names.length
            ? `${[...new Set(names)].join(', ')} (masked)`
            : 'No cookies from the send dialog.'}
        </p>
        <h4 className="font-medium">Response cookies</h4>
        <pre className="whitespace-pre-wrap">
          {received.map((h) => h.value).join('\n') || 'No cookies set.'}
        </pre>
      </div>
    );
  }
  if (!x) return <p>Connection details unavailable for this response.</p>;
  if (tab === 'Timing') return <Timing exchange={x} total={result.elapsedMs} />;
  return rows({
    Machine: 'This Mac',
    Environment: exchanges?.last?.environment ?? 'No environment',
    Request: `${x.method} ${x.route}`,
    'Request body': `${x.inputBytes} B`,
    Hops: x.hops.map((h) => `${h.method} ${h.status} (${h.protocol})`).join(' / '),
    Response: `${result.bytes} B in ${result.elapsedMs} ms`,
  });
}
