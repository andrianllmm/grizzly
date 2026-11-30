SELECT *, salary * 0.1 AS bonus
FROM employees
WHERE salary * 0.1 > 5000;
