#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

/* C has no queue, so this is the usual one: a ring that grows. */
typedef struct { int64_t *cells; size_t capacity, first, length; } Queue;

static void push(Queue *queue, int64_t cell) {
    if (queue->length == queue->capacity) {
        size_t capacity = queue->capacity ? queue->capacity * 2 : 16;
        int64_t *cells = malloc(capacity * sizeof *cells);
        if (!cells) exit(1);
        for (size_t i = 0; i < queue->length; i++) cells[i] = queue->cells[(queue->first + i) & (queue->capacity - 1)];
        free(queue->cells);
        *queue = (Queue){cells, capacity, 0, queue->length};
    }
    queue->cells[(queue->first + queue->length++) & (queue->capacity - 1)] = cell;
}

static int64_t pop(Queue *queue) {
    int64_t cell = queue->cells[queue->first];
    queue->first = (queue->first + 1) & (queue->capacity - 1);
    queue->length--;
    return cell;
}

int main(void) {
    int64_t side = 2000, *distance = malloc((size_t)(side * side) * sizeof *distance);
    if (!distance) return 1;
    for (int64_t cell = 0; cell < side * side; cell++) {
        int wall = cell / side % 4 == 2 && cell % side != cell / side * 7919 % (side - 2) + 1;
        int edge = cell < side || cell >= side * (side - 1) || cell % side == 0 || cell % side == side - 1;
        distance[cell] = wall || edge ? 0 : -1;
    }
    Queue cells = {0};
    distance[side + 1] = 1;
    push(&cells, side + 1);
    int64_t visited = 0, farthest = 0;
    const int64_t steps[] = {-1, 1, -side, side};
    while (cells.length) {
        int64_t cell = pop(&cells), next = distance[cell] + 1;
        visited++;
        farthest = next;
        for (int i = 0; i < 4; i++)
            if (distance[cell + steps[i]] < 0) {
                distance[cell + steps[i]] = next;
                push(&cells, cell + steps[i]);
            }
    }
    printf("%lld\n%lld\n", (long long)visited, (long long)farthest);
    free(cells.cells);
    free(distance);
}
