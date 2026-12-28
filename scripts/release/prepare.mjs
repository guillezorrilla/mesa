import { tagged } from './release.mjs';

if (process.argv[2] === '--check') console.log(tagged(false));
else tagged(true);
