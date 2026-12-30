import react from '@vitejs/plugin-react';

/**
 * React with its compiler, which memoizes components and hooks as it builds them (ADR-0054): in the
 * app's build and in its tests, so they run the code that ships. What reads the clock or a random
 * number while it renders is left as written, not kept at its first answer (useNow).
 */
export const reactCompiler = () =>
  react({ compiler: { environment: { validateNoImpureFunctionsInRender: true } } });
