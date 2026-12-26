import { useEffect, useState } from 'react';
import { usePlace } from '@/lib/place/usePlace';

/** The names of the person's SSH config that are no machine yet; none when they cannot be read. */
export function useFreeHosts() {
  const { mac, known } = usePlace();
  const [hosts, setHosts] = useState<string[]>([]);
  useEffect(() => {
    void mac
      ?.call('machines.hosts')
      .catch(() => undefined)
      .then((read) => read?.ok && setHosts(read.data));
  }, [mac]);
  const taken = known?.machines.map(({ alias }) => alias) ?? [];
  return hosts.filter((host) => !taken.includes(host));
}
