import babel from '@rolldown/plugin-babel';
import { reactCompilerPreset } from '@vitejs/plugin-react';

/**
 * The React Compiler, which memoizes components and hooks as it builds them (ADR-0053): in the
 * app's build and in its tests, so they run the code that ships.
 */
export const reactCompiler = () => babel({ presets: [reactCompilerPreset()] });
