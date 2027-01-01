import type { CollisionDetection } from '@dnd-kit/core';

/**
 * The place under the pointer, by where it is drawn now: dnd-kit's own pointerWithin moves each with
 * the scroll, and a column's status zones stay in sight.
 */
export const underPointer: CollisionDetection = ({ droppableContainers, pointerCoordinates }) => {
  if (!pointerCoordinates) return [];
  const { x, y } = pointerCoordinates;
  return droppableContainers
    .filter(({ node }) => {
      const box = node.current?.getBoundingClientRect();
      return box && x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
    })
    .map(({ id }) => ({ id }));
};
