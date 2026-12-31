import { ErrorLine } from '@/components/status/ErrorLine';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { ConnectionFields } from '../editor/ConnectionFields';
import { CredentialFields } from '../editor/CredentialFields';
import { CookieFields } from '../editor/send/CookieFields';
import { VariableFields } from '../editor/variables/VariableFields';
import { VariableInput } from '../editor/variables/VariableInput';
import type { RunAccess } from './useRunAccess';

export function RunAccessPanel({ access: a }: { access: RunAccess }) {
  return (
    <VariableFields variables={a.variables} className="grid gap-4">
      <Label htmlFor="api-run-origin" className="grid gap-1 text-sm">
        Private values go only to
        <Input
          id="api-run-origin"
          className="font-mono"
          autoComplete="off"
          spellCheck={false}
          placeholder="https://api.example.com"
          value={a.destination}
          onChange={(e) => a.setOrigin(e.target.value)}
        />
      </Label>
      {a.mixed && (
        <ErrorLine>
          The selected requests use different sign-in methods. Run each method on its own.
        </ErrorLine>
      )}
      {a.scheme && a.credentials && (
        <CredentialFields scheme={a.scheme} credentials={a.credentials} change={a.setCredentials} />
      )}
      {a.names.map((name, i) => (
        <Label
          key={name}
          htmlFor={`api-run-once-${i}`}
          className="grid gap-1 wrap-anywhere text-sm"
        >
          {name}
          <VariableInput
            id={`api-run-once-${i}`}
            secret
            value={a.values[name] ?? ''}
            onChange={(e) => a.setValue(name, e.target.value)}
          />
        </Label>
      ))}
      <ConnectionFields fields={a.fields} material={a.material} change={a.setMaterial} />
      {a.cookied && <CookieFields cookies={a.cookies} change={a.setCookies} />}
      <p className="text-muted-foreground text-xs">
        Used for this run and never saved or reported. Leave a value blank when a data column
        supplies it.
      </p>
    </VariableFields>
  );
}
