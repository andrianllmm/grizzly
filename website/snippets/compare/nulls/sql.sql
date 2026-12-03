SELECT *,
  COALESCE(qty, 0) * price AS revenue
FROM orders;
