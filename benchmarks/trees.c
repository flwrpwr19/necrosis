#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct Tree {
    struct Tree *left, *right;
} Tree;

static Tree *grow(int64_t depth) {
    Tree *tree = malloc(sizeof *tree);
    if (!tree) exit(1);
    tree->left = depth ? grow(depth - 1) : NULL;
    tree->right = depth ? grow(depth - 1) : NULL;
    return tree;
}

static int64_t count(const Tree *tree) {
    return (tree->left ? count(tree->left) : 0) + (tree->right ? count(tree->right) : 0) + 1;
}

static void drop(Tree *tree) {
    if (tree->left) drop(tree->left);
    if (tree->right) drop(tree->right);
    free(tree);
}

int main(void) {
    int64_t sum = 0;
    for (int round = 0; round < 100; round++) {
        Tree *tree = grow(16);
        sum += count(tree);
        drop(tree);
    }
    printf("%" PRId64 "\n", sum);
}
