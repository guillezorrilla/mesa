import { photoBudget } from '@mesa/core/phone';
import { ImageManipulator, SaveFormat } from 'expo-image-manipulator';
import { launchImageLibraryAsync } from 'expo-image-picker';

export const PHOTO_LIMIT = 4;

/** Keep the originals for retry. Resize just before sending so all photos share one message. */
export async function pickPhotos(remaining: number) {
  const picked = await launchImageLibraryAsync({
    mediaTypes: ['images'],
    allowsMultipleSelection: true,
    orderedSelection: true,
    selectionLimit: remaining,
    quality: 1,
  });
  return picked.assets?.map((asset) => asset.uri) ?? [];
}

async function jpeg(uri: string, budget: number) {
  for (const size of [1600, 1080, 720, 480]) {
    const image = await ImageManipulator.manipulate(uri, {
      maxWidth: size,
      maxHeight: size,
    }).renderAsync();
    const saved = await image.saveAsync({ base64: true, compress: 0.6, format: SaveFormat.JPEG });
    if (saved.base64 && saved.base64.length <= budget) return saved.base64;
  }
  throw new Error('A photo is too large. Try a smaller one or send fewer photos.');
}

export async function photoFields(uris: string[], text: string) {
  if (!uris.length) return {};
  const images = [];
  const budget = photoBudget(text) / uris.length;
  for (const uri of uris) images.push(await jpeg(uri, budget));
  // An older Mac reads only image. Never retry the turn to negotiate support.
  const [image, ...extraImages] = images;
  return extraImages.length ? { image, extraImages } : { image };
}
