import { useState } from 'react';
import { Alert } from 'react-native';
import { PHOTO_LIMIT, pickPhotos } from './pickPhoto';

export function usePhoto() {
  const [photos, setPhotos] = useState<string[]>([]);
  const [picking, setPicking] = useState(false);
  async function attach() {
    setPicking(true);
    try {
      const picked = await pickPhotos(PHOTO_LIMIT - photos.length);
      setPhotos((current) => [...current, ...picked].slice(0, PHOTO_LIMIT));
    } catch (error) {
      Alert.alert('Could not attach photos', String(error));
    } finally {
      setPicking(false);
    }
  }
  return { photos, setPhotos, attach, picking };
}
